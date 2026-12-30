//! Document loader — fetches a URL and produces a `LoadedDocument`.
//!
//! A load has three steps, and each takes what the one before returns:
//! [`receive_document`] fetches the document, [`DocumentResponse::accept`] decides
//! whether it may be shown where it is embedded, and [`publish_document`] parses it
//! and fetches its style sheets, scripts and images. HTML §7.4.5 has the same order:
//! a response that refuses framing never reaches *loading a document*.

use std::fmt;

use elidex_ecs::{EcsDom, Entity, LinkStylesheet};
use elidex_net::broker::NetworkHandle;
use elidex_net::NetError;
#[cfg(test)]
use elidex_plugin::DomString;
use elidex_plugin::SandboxingFlagSet;
use elidex_script_element::{ScriptEncoding, ScriptSchedule, ScriptSource};

use crate::document_scheme::{document_scheme, DocumentScheme};
use crate::image_requests::load_images;
use crate::resource::{extract_style_sources, StyleSource};

/// A fully loaded document with parsed DOM and resolved sub-resources.
pub struct LoadedDocument {
    /// The ECS DOM tree.
    pub dom: EcsDom,
    /// The document root entity.
    pub document: Entity,
    /// Resolved scripts (inline source + fetched external source), in the order they run.
    pub scripts: Vec<ResolvedScript>,
    /// The final URL after redirects. The document and its history entry take it
    /// (HTML §7.4.5 create navigation params by fetching, step 21.21-21.22).
    pub url: url::Url,
    /// Whether at least one redirect was followed. The history entry's classic
    /// history API state is then cleared (same algorithm, step 21.17). The URL
    /// alone cannot say this: a redirect chain can return to the URL it started from.
    pub redirected: bool,
    /// URL of the Web App Manifest (`<link rel="manifest">`), if discovered.
    pub manifest_url: Option<url::Url>,
}

pub use elidex_script_element::ResolvedScript;
use elidex_script_element::ScriptResult;

/// Prepare in parser order and run deferred scripts last (HTML §13.2.7
/// The end, step 7). The loader appends preparation errors after the batch
/// so their tasks cannot run between parser evaluations.
///
/// Without a loader, only inline scripts and preparation errors are available.
/// A script with `async` runs in document order with the others.
fn resolve_scripts(
    dom: &mut EcsDom,
    document: Entity,
    scripts: &[Entity],
    sandbox_flags: SandboxingFlagSet,
    mut fetch: impl FnMut(&str, ScriptEncoding) -> Option<ScriptResult>,
) -> Vec<ResolvedScript> {
    let mut resolved = Vec::new();
    let mut deferred = Vec::new();
    let mut preparation_errors = Vec::new();
    for &entity in scripts {
        let Some(script) =
            elidex_script_element::prepare(dom, entity, Some(document), sandbox_flags)
        else {
            continue;
        };
        let result = match script.source {
            ScriptSource::Inline(text) => ScriptResult::Inline(text),
            ScriptSource::External(src, _) if src.is_empty() => ScriptResult::PreparationError,
            ScriptSource::External(src, encoding) => {
                let Some(result) = fetch(&src.to_scalar(), encoding) else {
                    continue;
                };
                result
            }
        };
        let list = if result == ScriptResult::PreparationError {
            &mut preparation_errors
        } else if script.schedule == ScriptSchedule::AfterParsing {
            &mut deferred
        } else {
            &mut resolved
        };
        list.push(ResolvedScript {
            document,
            result,
            entity,
        });
    }
    resolved.append(&mut deferred);
    // Submit the preparation errors as tasks after the parser batch.
    // Ordinary tasks still settle between successive parser evaluations.
    resolved.append(&mut preparation_errors);
    resolved
}

/// Prepare the scripts of a document that is built without a network, and
/// return inline scripts and preparation errors. The URL is resolved even
/// when the embedding does not fetch subresources. `scripts` is
/// [`ParseResult::scripts`](elidex_html_parser::ParseResult::scripts).
#[must_use]
pub fn prepare_inline_scripts(
    dom: &mut EcsDom,
    document: Entity,
    scripts: &[Entity],
    sandbox_flags: SandboxingFlagSet,
    base: Option<&url::Url>,
) -> Vec<ResolvedScript> {
    resolve_scripts(dom, document, scripts, sandbox_flags, |src, _| {
        url::Url::options()
            .base_url(base)
            .parse(src)
            .is_err()
            .then_some(ScriptResult::PreparationError)
    })
}

/// Why a load has no document: an error of [`receive_document`] or of
/// [`DocumentResponse::accept`].
#[derive(Debug)]
pub enum LoadError {
    /// A network error occurred while fetching the document or a sub-resource.
    Network(NetError),
    /// The URL is invalid or unsupported.
    InvalidUrl(String),
    /// elidex loads no documents with this scheme ([`document_scheme()`]).
    UnsupportedScheme(String),
    /// The response, whose final URL this is, may not be shown in its frame.
    FramingRefused(url::Url),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(e) => write!(f, "network error: {e}"),
            Self::InvalidUrl(msg) => write!(f, "invalid URL: {msg}"),
            Self::UnsupportedScheme(scheme) => write!(f, "unsupported scheme: {scheme}"),
            Self::FramingRefused(url) => write!(
                f,
                "framing refused by frame-ancestors or X-Frame-Options: {}",
                elidex_net::display_url(url)
            ),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Network(e) => Some(e),
            Self::InvalidUrl(_) | Self::UnsupportedScheme(_) | Self::FramingRefused(_) => None,
        }
    }
}

impl From<NetError> for LoadError {
    fn from(err: NetError) -> Self {
        Self::Network(err)
    }
}

/// Create a GET request with no headers or body for the given URL.
pub(super) fn make_get_request(url: url::Url) -> elidex_net::Request {
    elidex_net::Request {
        method: "GET".to_string(),
        url,
        headers: Vec::new(),
        body: bytes::Bytes::new(),
        ..Default::default()
    }
}

/// Parse a fetched response body with design doc §11.3 progressive
/// degradation, logging which tier produced the tree.
///
/// Tries the strict parser first (`ParseTier::Clean`), falling back to the
/// tolerant html5ever backend (`ParseTier::Recovered`) on a parse error. The
/// `tier` debug log makes the strict-vs-fallback gradient observable; each
/// parse warning is surfaced individually.
fn parse_body(
    body: &[u8],
    charset_hint: Option<&str>,
    url: &url::Url,
) -> elidex_html_parser::ParseResult {
    let parse_result = elidex_html_parser::parse_progressive(body, charset_hint);
    tracing::debug!(
        tier = ?parse_result.tier,
        encoding = ?parse_result.encoding,
        "parsed {} ({} parse warning(s))",
        elidex_net::display_url(url),
        parse_result.errors.len(),
    );
    for err in &parse_result.errors {
        tracing::warn!("HTML parse warning: {err}");
    }
    parse_result
}

/// The response to a request for a document, after its redirects.
pub struct DocumentResponse {
    status: u16,
    /// The final URL, after redirects.
    url: url::Url,
    redirected: bool,
    /// The header list, in order.
    headers: Vec<(String, String)>,
    body: bytes::Bytes,
}

/// Whether a response may be shown in a frame, from its header list and its final URL.
pub type FramingCheck<'a> = Box<dyn FnOnce(&[(String, String)], &url::Url) -> bool + 'a>;

/// Where a document is shown.
pub enum Embedding<'a> {
    /// In a top-level traversable, where no framing check applies.
    TopLevel,
    /// In a frame, if the check allows it.
    Framed(FramingCheck<'a>),
}

/// A response that may be shown where it is embedded. Only
/// [`DocumentResponse::accept`] makes one.
pub struct AcceptedResponse(DocumentResponse);

impl AcceptedResponse {
    /// The final URL determines where to install the document before publication.
    #[must_use]
    pub fn url(&self) -> &url::Url {
        &self.0.url
    }
}

/// Fetch the document at `url`, following redirects. No other resource is requested.
///
/// When `request` is `Some`, that request is sent instead of a default GET.
/// This enables POST form submissions.
///
/// # Errors
///
/// [`LoadError::UnsupportedScheme`], without a request, if [`document_scheme()`] says that
/// the document is not fetched, and [`LoadError::Network`] if there is no response.
pub fn receive_document(
    url: &url::Url,
    request: Option<elidex_net::Request>,
    network_handle: &NetworkHandle,
) -> Result<DocumentResponse, LoadError> {
    if document_scheme(url) != DocumentScheme::Fetched {
        return Err(LoadError::UnsupportedScheme(url.scheme().to_owned()));
    }
    let req = request.unwrap_or_else(|| make_get_request(url.clone()));
    let response = network_handle
        .fetch_blocking(req)
        .map_err(|e| NetError::new(elidex_net::NetErrorKind::Other, e))?;
    if !is_ok_status(response.status) {
        tracing::warn!("HTTP {}: {}", response.status, elidex_net::display_url(url));
    }
    Ok(DocumentResponse {
        status: response.status,
        redirected: response.url_list.len() > 1,
        url: response.url,
        headers: response.headers,
        body: response.body,
    })
}

impl DocumentResponse {
    /// Decide whether the response may be shown in `embedding`. Its body is not read.
    ///
    /// `None` if it may, but makes no document: its status is 204 or 205 (HTML §7.4.5
    /// *attempt to populate the history entry's document* step 5.6). The navigable then
    /// keeps the document it has (§7.4.2.3.1 *finalize a cross-document navigation*
    /// step 3).
    ///
    /// # Errors
    ///
    /// [`LoadError::FramingRefused`] if the check of [`Embedding::Framed`] says no.
    pub fn accept(self, embedding: Embedding<'_>) -> Result<Option<AcceptedResponse>, LoadError> {
        let allowed = match embedding {
            Embedding::TopLevel => true,
            Embedding::Framed(check) => check(&self.headers, &self.url),
        };
        if !allowed {
            return Err(LoadError::FramingRefused(self.url));
        }
        Ok((!matches!(self.status, 204 | 205)).then(|| AcceptedResponse(self)))
    }
}

/// Make the document of an accepted response.
///
/// 1. Detects charset from the `Content-Type` header.
/// 2. Parses the HTML with `parse_progressive()` (design doc §11.3
///    strict-first dispatch: the strict parser for conforming HTML5, falling
///    back to the tolerant html5ever backend on a parse error).
/// 3. Extracts and fetches external stylesheets.
/// 4. Extracts and fetches external scripts.
/// 5. Extracts, fetches, and decodes images (`<img src="...">`).
/// 6. Extracts the manifest URL.
///
/// Sub-resource fetch errors are logged and skipped (the page still loads).
#[must_use]
pub fn publish_document(
    accepted: AcceptedResponse,
    network_handle: &NetworkHandle,
    sandbox_flags: SandboxingFlagSet,
) -> LoadedDocument {
    let AcceptedResponse(response) = accepted;

    // 1. Extract charset from Content-Type header.
    let mime = response_mime(&response.headers);
    let charset_hint = mime.as_ref().and_then(|m| m.parameter("charset"));

    // 2. Parse the HTML with design doc §11.3 progressive degradation
    //    (strict-first, tolerant fallback) and log which tier produced it.
    let parse_result = parse_body(&response.body, charset_hint, &response.url);
    let mut dom = parse_result.dom;
    let document = parse_result.document;
    if let Some(label) = parse_result.encoding {
        ScriptEncoding::set_document(&mut dom, document, label);
    }

    // 3. Extract and fetch stylesheets.
    // The cascade parses the attached sources with its own property registry.
    for StyleSource { href, entity } in &extract_style_sources(&dom, document) {
        match resolve_and_fetch_text(&response.url, href, network_handle, TextDestination::Style) {
            Ok((css_text, sheet_url)) => {
                // HTML §4.6.8.23: a successfully fetched stylesheet
                // resource becomes the link's associated CSS style
                // sheet — store it on the `<link>` entity so the VM
                // CSSOM surface (`document.styleSheets` / `link.sheet`)
                // can reach it. Failed fetches attach nothing, so
                // component presence == associated sheet exists.
                // Warn (rather than `let _`) if the attach fails so a
                // dropped component — which would make `link.sheet`
                // wrongly read null — is not lost silently.
                if let Err(e) = dom.world_mut().insert_one(
                    *entity,
                    LinkStylesheet {
                        source: css_text.into(),
                        href: sheet_url.to_string(),
                        version: 1,
                    },
                ) {
                    tracing::warn!(
                        "Failed to attach loaded stylesheet for {}: {e}",
                        display_reference(&response.url, href)
                    );
                }
            }
            Err(e) => {
                tracing::warn!(
                    "Failed to fetch stylesheet {}: {e}",
                    display_reference(&response.url, href)
                );
            }
        }
    }

    // 4. Prepare the scripts and fetch the external ones.
    let scripts = resolve_scripts(
        &mut dom,
        document,
        &parse_result.scripts,
        sandbox_flags,
        |src, encoding| match resolve_and_fetch_text(
            &response.url,
            src,
            network_handle,
            TextDestination::Script(encoding),
        ) {
            Ok((js_text, _)) => Some(ScriptResult::External(js_text.into())),
            Err(LoadError::InvalidUrl(_)) => Some(ScriptResult::PreparationError),
            Err(e) => {
                tracing::warn!(
                    "Failed to fetch script {}: {e}",
                    display_reference(&response.url, src)
                );
                Some(ScriptResult::FetchError)
            }
        },
    );

    // 5. Extract and fetch images.
    load_images(&mut dom, document, &response.url, network_handle);

    // 6. Extract manifest URL (<link rel="manifest">).
    let manifest_url = extract_manifest_url(&dom, document, &response.url);

    LoadedDocument {
        dom,
        document,
        scripts,
        url: response.url,
        redirected: response.redirected,
        manifest_url,
    }
}

/// Extract `<link rel="manifest" href="...">` URL from the DOM.
///
/// Per W3C Web App Manifest: only the first `<link rel="manifest">` is used.
fn extract_manifest_url(dom: &EcsDom, document: Entity, base_url: &url::Url) -> Option<url::Url> {
    use elidex_ecs::Attributes;

    // BFS to preserve document order (first <link rel="manifest"> wins per spec).
    let mut queue = std::collections::VecDeque::from(dom.children(document));
    while let Some(entity) = queue.pop_front() {
        queue.extend(dom.children(entity));

        if !dom.with_tag_name(entity, |t| {
            t.is_some_and(|s| s.eq_ignore_ascii_case("link"))
        }) {
            continue;
        }
        let world = dom.world();
        let Ok(attrs) = world.get::<&Attributes>(entity) else {
            continue;
        };
        if attrs.get("rel").is_some_and(|rel| {
            rel.ascii_whitespace_tokens().any(|r| {
                r.as_scalar()
                    .is_some_and(|s| s.eq_ignore_ascii_case("manifest"))
            })
        }) {
            if let Some(href) = attrs.get("href") {
                if let Ok(url) = base_url.join(&href.to_scalar()) {
                    return Some(url);
                }
            }
        }
    }
    None
}

/// Fetch §2.2.3, ok status.
pub(super) fn is_ok_status(status: u16) -> bool {
    (200..=299).contains(&status)
}

/// Resolve a potentially relative URL against a base and fetch the response.
///
/// Supports `http:`, `https:`, and `data:` schemes.
fn resolve_and_fetch(
    base: &url::Url,
    href: &str,
    network_handle: &NetworkHandle,
) -> Result<elidex_net::Response, LoadError> {
    let resolved = base
        .join(href)
        .map_err(|e| LoadError::InvalidUrl(e.to_string()))?;
    if resolved.scheme() == "data" {
        let parsed = elidex_net::data_url::parse_data_url(&resolved)?;
        return Ok(elidex_net::Response {
            status: 200,
            headers: vec![("content-type".into(), parsed.media_type)],
            body: parsed.body,
            url: resolved.clone(),
            version: elidex_net::HttpVersion::H1,
            url_list: vec![resolved],
            encoded_size: None,
            status_message: std::borrow::Cow::Borrowed(&[]),
            is_redirect_tainted: false,
        });
    }
    network_handle
        .fetch_blocking(make_get_request(resolved))
        .map_err(|e| NetError::new(elidex_net::NetErrorKind::Other, e).into())
}

/// The URL that `reference` names, in the form for a log (`elidex_net::display_url`).
/// A reference that does not parse is not repeated: a username and password in it
/// could not be removed.
pub(super) fn display_reference(base: &url::Url, reference: &str) -> String {
    base.join(reference).map_or_else(
        |_| "an invalid URL".to_owned(),
        |url| elidex_net::display_url(&url).to_string(),
    )
}

fn response_mime(headers: &[(String, String)]) -> Option<elidex_plugin::MimeType> {
    elidex_plugin::MimeType::extract(
        headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("content-type"))
            .map(|(_, value)| value),
    )
}

#[derive(Clone, Copy)]
enum TextDestination {
    Style,
    Script(ScriptEncoding),
}

/// Fetch §4.1 steps 20 and 22, §2.10 and §3.6.1. A 200 response with
/// zero bytes still has a body, unlike a response with a null body status.
fn blocked_script(response: &elidex_net::Response, mime: Option<&elidex_plugin::MimeType>) -> bool {
    if matches!(response.status, 204 | 205) {
        return true;
    }
    let essence = mime.map_or("", elidex_plugin::MimeType::essence);
    let nosniff = response
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("x-content-type-options"))
        .and_then(|(_, value)| elidex_api_fetch::split_header_value(value).next())
        .is_some_and(|v| v.eq_ignore_ascii_case("nosniff"));
    (nosniff && !elidex_api_fetch::is_javascript_mime_essence(essence))
        || essence == "text/csv"
        || ["image/", "audio/", "video/"]
            .iter()
            .any(|prefix| essence.starts_with(prefix))
}

/// Resolve a potentially relative URL against a base and fetch its text
/// content. Returns the decoded text **and** the resolved/final response
/// URL (post-redirect) — the latter is used as `StyleSheet.href` for an
/// external `<link>` stylesheet.
///
/// Stylesheets still use UTF-8. Classic scripts use their prepared encoding as fallback.
fn resolve_and_fetch_text(
    base: &url::Url,
    href: &str,
    network_handle: &NetworkHandle,
    destination: TextDestination,
) -> Result<(String, url::Url), LoadError> {
    let response = resolve_and_fetch(base, href, network_handle)?;
    // HTML §8.1.4.2 fetch a classic script, step 5.2, and §4.2.4.3
    // default fetch and process the linked resource, step 6.2.
    if !is_ok_status(response.status) {
        return Err(NetError::new(
            elidex_net::NetErrorKind::Other,
            format!("HTTP {}", response.status),
        )
        .into());
    }
    if let TextDestination::Script(encoding) = destination {
        let mime = response_mime(&response.headers);
        if blocked_script(&response, mime.as_ref()) {
            return Err(NetError::new(
                elidex_net::NetErrorKind::Other,
                "unusable classic script response",
            )
            .into());
        }
        let charset = mime.as_ref().and_then(|m| m.parameter("charset"));
        return Ok((encoding.decode(&response.body, charset), response.url));
    }
    // L-10: Log non-UTF-8 stylesheets before lossy conversion.
    if std::str::from_utf8(&response.body).is_err() {
        tracing::debug!(
            "Non-UTF-8 response body for {}, using lossy conversion",
            elidex_net::display_url(&response.url)
        );
    }
    let body = String::from_utf8_lossy(&response.body).into_owned();
    Ok((body, response.url))
}

#[cfg(test)]
mod resource_wide_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::{Attributes, ScriptState};

    // HTML §7.4.5, attempt to populate the history entry's document.
    #[test]
    fn fetch_redirect_steps_document_status() {
        let url = url::Url::parse("https://example.test/").unwrap();
        let response = elidex_net::Response {
            url: url.clone(),
            url_list: vec![url.clone()],
            headers: vec![("Content-Type".into(), "text/html".into())],
            version: elidex_net::HttpVersion::H1,
            status: 302,
            body: bytes::Bytes::from_static(b"<!doctype html><script>42</script>"),
            encoded_size: None,
            status_message: std::borrow::Cow::Borrowed(&[]),
            is_redirect_tainted: false,
        };
        let handle = NetworkHandle::mock_with_responses(vec![(url.clone(), Ok(response))]);
        let accepted = receive_document(&url, None, &handle)
            .unwrap()
            .accept(Embedding::TopLevel)
            .unwrap()
            .unwrap();
        let doc = publish_document(accepted, &handle, SandboxingFlagSet::unsandboxed());
        assert!(!doc.redirected);
        assert_eq!(doc.url, url);
        assert_eq!(doc.scripts[0].result, ScriptResult::Inline("42".into()));
    }

    /// Parse `html` and resolve its scripts; `src` values stand for their text.
    fn resolved(html: &str, sandbox_flags: SandboxingFlagSet) -> Vec<DomString> {
        let parsed = elidex_html_parser::parse_progressive_str(html);
        let mut dom = parsed.dom;
        resolve_scripts(
            &mut dom,
            parsed.document,
            &parsed.scripts,
            sandbox_flags,
            |src, _| {
                Some(if src == "missing" {
                    ScriptResult::FetchError
                } else {
                    ScriptResult::External(src.into())
                })
            },
        )
        .into_iter()
        .filter_map(|script| match script.result {
            ScriptResult::Inline(text) | ScriptResult::External(text) => Some(text),
            ScriptResult::FetchError | ScriptResult::PreparationError => None,
        })
        .collect()
    }

    /// The same body for the strict and the tolerant parser.
    fn both_tiers(body: &str) -> [String; 2] {
        [
            format!("<!DOCTYPE html><html><head></head><body>{body}</body></html>"),
            body.to_owned(),
        ]
    }

    #[test]
    fn deferred_scripts_run_last() {
        for html in both_tiers(
            "<script src=one defer></script><script src=two></script>\
             <script src=three defer></script><script>four</script>",
        ) {
            assert_eq!(
                resolved(&html, SandboxingFlagSet::unsandboxed()),
                ["two", "four", "one", "three"]
            );
        }
    }

    #[test]
    fn a_logged_reference_has_no_username_or_password() {
        let base = url::Url::parse("https://user:pw@example.com/a/").unwrap();
        let shown = |reference: &str| display_reference(&base, reference);
        assert_eq!(shown("b.css?q"), "https://example.com/a/b.css?q");
        assert_eq!(shown("//u:p@cdn.example/c.js"), "https://cdn.example/c.js");
        assert_eq!(shown("https://u:secret@[/x"), "an invalid URL");
    }

    #[test]
    fn the_error_for_a_reference_that_does_not_parse_does_not_repeat_it() {
        let base = url::Url::parse("https://example.com/").unwrap();
        let handle = elidex_net::broker::NetworkHandle::mock_with_responses(Vec::new());
        let error = resolve_and_fetch(&base, "https://u:secret@[/x", &handle).unwrap_err();
        assert!(!error.to_string().contains("secret"), "{error}");
    }

    #[test]
    fn only_external_scripts_are_deferred_and_async_wins() {
        for html in both_tiers(
            "<script defer>1</script><script src=2 async defer></script>\
             <script src=5 defer></script><script async>3</script><script>4</script>",
        ) {
            assert_eq!(
                resolved(&html, SandboxingFlagSet::unsandboxed()),
                ["1", "2", "3", "4", "5"]
            );
        }
    }

    #[test]
    fn svg_script_is_fetched_by_href_and_its_text_ignored() {
        for html in both_tiers(
            "<svg><script href=one>x</script><script xlink:href=two>x</script>\
             <script href=three /><script href=missing>x</script>\
             <script href=four xlink:href=no /><script xlink:href=no href=five />\
             <script href='' xlink:href=no /></svg>",
        ) {
            assert_eq!(
                resolved(&html, SandboxingFlagSet::unsandboxed()),
                ["one", "two", "three", "four", "five"]
            );
        }
    }

    #[test]
    fn adjacent_html_prepares_only_the_document_script() {
        for markup in ["<script>b</script>", "<script>b</script></stray>"] {
            let parsed = elidex_html_parser::parse_progressive_str(
                "<!DOCTYPE html><html><head></head><body><script>a</script></body></html>",
            );
            let (mut dom, document) = (parsed.dom, parsed.document);
            let original = parsed.scripts[0];
            let body = dom.query_by_tag("body")[0];
            let record = elidex_script_session::apply_insert_adjacent_html(
                &mut dom,
                body,
                "beforeend",
                &markup.into(),
            )
            .unwrap()
            .unwrap();
            let [inserted] = record.added_nodes[..] else {
                panic!("expected one script");
            };
            assert!(dom.is_connected(inserted));
            assert_eq!(
                *dom.world().get::<&ScriptState>(inserted).unwrap(),
                ScriptState::parsed_in_fragment()
            );
            let scripts = prepare_inline_scripts(
                &mut dom,
                document,
                &[original, inserted],
                SandboxingFlagSet::unsandboxed(),
                None,
            );
            assert_eq!(scripts.len(), 1);
            assert_eq!(scripts[0].entity, original);
        }
    }

    /// A script of a template is prepared with the page, and starts once it or
    /// a clone of it is in the document.
    #[test]
    fn template_script_runs_once_for_each_clone_and_once_itself() {
        for html in both_tiers("<template><script>a</script></template>") {
            let parsed = elidex_html_parser::parse_progressive_str(&html);
            let (mut dom, document) = (parsed.dom, parsed.document);
            let run = |dom: &mut EcsDom, script| {
                let flags = SandboxingFlagSet::unsandboxed();
                prepare_inline_scripts(dom, document, &[script], flags, None).len()
            };
            let [script] = parsed.scripts[..] else {
                panic!("one script")
            };
            assert_eq!(run(&mut dom, script), 0);
            let state = (*dom.world().get::<&ScriptState>(script).unwrap()).clone();
            assert_eq!(state, ScriptState::default());

            let template = dom.query_by_tag("template")[0];
            let contents = dom.template_contents_fragment(template).unwrap();
            let body = dom.query_by_tag("body")[0];
            for _ in 0..2 {
                let owner = dom.node_document_for_new_nodes(body);
                let clone = dom.clone_subtree(contents, &mut Vec::new(), owner).unwrap();
                let clone = dom.children(clone)[0];
                assert!(dom.append_child(body, clone));
                assert_eq!(run(&mut dom, clone), 1);
                assert_eq!(run(&mut dom, clone), 0);
            }
            assert!(dom.append_child(body, script));
            assert_eq!(run(&mut dom, script), 1);
        }
    }

    #[test]
    fn scripts_of_declarative_shadow_trees_run_in_markup_order() {
        for html in both_tiers(
            "<div><script>one</script><template shadowrootmode=open>\
             <script>two</script></template><script>three</script></div>",
        ) {
            assert_eq!(
                resolved(&html, SandboxingFlagSet::unsandboxed()),
                ["one", "two", "three"]
            );
        }
    }

    #[test]
    fn classic_script_decode_uses_response_element_then_document_encoding() {
        let response = DocumentResponse {
            status: 200,
            url: url::Url::parse("https://example.test/").unwrap(),
            redirected: false,
            headers: vec![("Content-Type".into(), "text/html;charset=windows-1252".into())],
            body: bytes::Bytes::from_static(br#"<!doctype html><html><head>
                <script charset="utf-8" src="data:text/javascript;charset=windows-1252,%E9"></script>
                <script charset="shift_jis" src="data:text/javascript;charset=bogus,%82%A0"></script>
                <script charset="bogus" src="data:text/javascript,%E9"></script>
                <script src="data:text/javascript;charset=windows-1252,%EF%BB%BF%C3%A9"></script>
                </head><body></body></html>"#),
        };
        let page = publish_document(
            response.accept(Embedding::TopLevel).unwrap().unwrap(),
            &NetworkHandle::disconnected(),
            SandboxingFlagSet::unsandboxed(),
        );
        assert_eq!(page.scripts.len(), 4);
        for (script, expected) in page.scripts.iter().zip(["é", "あ", "é", "é"]) {
            assert_eq!(script.result, ScriptResult::External(expected.into()));
        }
    }

    #[test]
    fn classic_script_response_filters_preserve_permissive_and_data_cases() {
        let url = url::Url::parse("https://example.test/").unwrap();
        let handle = NetworkHandle::disconnected();
        let fetch = |src| {
            resolve_and_fetch_text(
                &url,
                src,
                &handle,
                TextDestination::Script(ScriptEncoding::default()),
            )
        };
        let style = resolve_and_fetch_text(
            &url,
            "data:text/css;charset=windows-1252,%E9",
            &handle,
            TextDestination::Style,
        )
        .unwrap();
        assert_eq!(style.0, "�");
        assert_eq!(fetch("data:,ok").unwrap().0, "ok");
        assert_eq!(fetch("data:text/javascript,").unwrap().0, "");
        assert!(fetch("data:image/png,wrong").is_err());
        for (status, mime, nosniff, allowed) in [
            (204, "text/javascript", false, false),
            (205, "text/javascript", false, false),
            (200, "image/png", false, false),
            (200, "audio/mp4", false, false),
            (200, "video/mp4", false, false),
            (200, "text/csv", false, false),
            (200, "text/plain", true, false),
            (200, "text/plain", false, true),
            (200, "", false, true),
            (200, "", true, false),
            (200, "Text/JavaScript; charset=utf-8", true, true),
        ] {
            let mut response = resolve_and_fetch(&url, "data:,ok", &handle).unwrap();
            response.status = status;
            response.headers.clear();
            if !mime.is_empty() {
                response.headers.push(("Content-Type".into(), mime.into()));
            }
            if nosniff {
                response
                    .headers
                    .push(("X-Content-Type-Options".into(), "NoSnIfF, other".into()));
            }
            assert_eq!(
                !blocked_script(&response, response_mime(&response.headers).as_ref()),
                allowed,
                "{status} {mime} {nosniff}"
            );
        }
    }

    #[test]
    fn parser_script_fetch_failure_keeps_its_place() {
        let parsed = elidex_html_parser::parse_progressive_str(
            "<script>a</script><script src=missing></script><script>b</script>",
        );
        let mut dom = parsed.dom;
        let scripts = resolve_scripts(
            &mut dom,
            parsed.document,
            &parsed.scripts,
            SandboxingFlagSet::unsandboxed(),
            |_, _| Some(ScriptResult::FetchError),
        );
        assert_eq!(scripts.len(), 3);
        assert_eq!(scripts[1].entity, parsed.scripts[1]);
        assert_eq!(scripts[1].result, ScriptResult::FetchError);
    }

    #[test]
    fn only_successful_scripts_supply_source_text() {
        for html in both_tiers(
            "<template><script>a</script></template><script type=x>b</script>\
             <script src=missing></script><script></script><script>c</script>",
        ) {
            assert_eq!(resolved(&html, SandboxingFlagSet::unsandboxed()), ["c"]);
        }
    }

    #[test]
    fn script_without_end_tag_neither_runs_nor_is_fetched() {
        for html in [
            "<script>a</script><script>b",
            "<script>a</script><script src=b>",
        ] {
            assert_eq!(resolved(html, SandboxingFlagSet::unsandboxed()), ["a"]);
        }
    }

    #[test]
    fn sandboxed_document_runs_and_fetches_nothing() {
        let parsed =
            elidex_html_parser::parse_progressive_str("<script src=a></script><script>b</script>");
        let mut dom = parsed.dom;
        let flags = elidex_plugin::parse_sandboxing_directive("");
        let scripts = resolve_scripts(
            &mut dom,
            parsed.document,
            &parsed.scripts,
            flags,
            |src, _| panic!("fetched {src}"),
        );
        assert!(scripts.is_empty());
    }

    #[test]
    fn inline_source_keeps_dom_units_until_vm_input() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let script = dom.create_element_ownerless_fixture("script", Attributes::default());
        assert!(dom.append_child(doc, script));
        for units in [vec![39, 0xd83d], vec![0xde00, 0xd800, 39]] {
            let text = dom.create_text_ownerless_fixture(DomString::from_units(units));
            assert!(dom.append_child(script, text));
        }
        let scripts = prepare_inline_scripts(
            &mut dom,
            doc,
            &[script],
            SandboxingFlagSet::unsandboxed(),
            None,
        );
        let ScriptResult::Inline(text) = &scripts[0].result else {
            panic!()
        };
        assert_eq!(
            text.units().collect::<Vec<_>>(),
            [39, 0xd83d, 0xde00, 0xd800, 39]
        );
        assert_eq!(text.to_scalar(), "'😀�'");
    }

    fn mime_record_document(content_type: &str, body: &'static [u8]) {
        let url = url::Url::parse("https://example.test/").unwrap();
        let response = elidex_net::Response {
            url: url.clone(),
            url_list: vec![url.clone()],
            headers: vec![("Content-Type".into(), content_type.into())],
            version: elidex_net::HttpVersion::H1,
            status: 200,
            body: bytes::Bytes::from_static(body),
            encoded_size: None,
            status_message: std::borrow::Cow::Borrowed(&[]),
            is_redirect_tainted: false,
        };
        let handle = NetworkHandle::mock_with_responses(vec![(url.clone(), Ok(response))]);
        let accepted = receive_document(&url, None, &handle)
            .unwrap()
            .accept(Embedding::TopLevel)
            .unwrap()
            .unwrap();
        let doc = publish_document(accepted, &handle, SandboxingFlagSet::unsandboxed());
        assert_eq!(
            doc.scripts[0].result,
            ScriptResult::Inline("あ".into()),
            "{content_type}"
        );
    }

    const UTF8_PAGE: &[u8] = "<!doctype html><meta charset=utf-8><script>あ</script>".as_bytes();

    #[test]
    fn mime_record_html_parameter_names() {
        mime_record_document("text/html;1234567é", UTF8_PAGE);
    }

    #[test]
    fn mime_record_html_charset() {
        for value in [
            r#"text/html;x="a;charset=shift_jis;b""#,
            r#"text/html; CHARSET="UTF-8""#,
            "text/html;boundary=something;Charset=utf-8",
            "text/html;charset=shift_jis, text/html;charset=utf-8",
        ] {
            mime_record_document(value, UTF8_PAGE);
        }
    }

    #[test]
    fn mime_record_html_header_precedes_meta() {
        mime_record_document(
            "text/html; Charset=\"Shift_JIS\", text/html",
            b"<!doctype html><meta charset=utf-8><script>\x82\xa0</script>",
        );
    }

    #[test]
    fn load_error_display() {
        let err = LoadError::InvalidUrl("bad url".to_string());
        assert!(err.to_string().contains("bad url"));
    }

    #[test]
    fn load_error_from_net_error() {
        let net_err = NetError::new(elidex_net::NetErrorKind::Timeout, "timed out");
        let err: LoadError = net_err.into();
        assert!(matches!(err, LoadError::Network(_)));
    }
}
