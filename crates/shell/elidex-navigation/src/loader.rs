//! Document loader — fetches a URL and produces a `LoadedDocument`.
//!
//! A load has three steps, and each takes what the one before returns:
//! [`receive_document`] fetches the document, [`DocumentResponse::accept`] decides
//! whether it may be shown where it is embedded, and [`publish_document`] parses it
//! and fetches its style sheets, scripts and images. HTML §7.4.5 has the same order:
//! a response that refuses framing never reaches *loading a document*.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use elidex_ecs::{BackgroundImages, EcsDom, Entity, ImageData, LinkStylesheet};
use elidex_net::broker::NetworkHandle;
use elidex_net::NetError;
use elidex_plugin::background::BackgroundImage;
use elidex_plugin::{ComputedStyle, DomString, SandboxingFlagSet};
use elidex_script_element::{ScriptSchedule, ScriptSource};

use crate::document_scheme::{document_scheme, DocumentScheme};
use crate::resource::{extract_image_sources, extract_style_sources, StyleSource};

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

/// A script ready for execution.
#[derive(Debug)]
pub struct ResolvedScript {
    /// The JavaScript source code.
    pub source: elidex_plugin::DomString,
    /// The entity of the `<script>` element in the DOM.
    pub entity: Entity,
}

impl ResolvedScript {
    /// Source for the VM's scalar-only script input. This conversion is lossy for
    /// isolated surrogates until VM P4 implements #11-vm-source-text-code-points.
    #[must_use]
    pub fn source_for_vm(&self) -> std::borrow::Cow<'_, str> {
        self.source.to_scalar()
    }
}

/// Prepare the scripts a parser created, in its order, and return those that
/// run, in the order they run: the deferred ones come last
/// (HTML §13.2.7 The end, step 5).
///
/// `fetch` returns the text at a `src`, or `None` if there is none to run.
/// A script with `async` runs in document order with the others.
fn resolve_scripts(
    dom: &mut EcsDom,
    document: Entity,
    scripts: &[Entity],
    sandbox_flags: SandboxingFlagSet,
    mut fetch: impl FnMut(&str) -> Option<DomString>,
) -> Vec<ResolvedScript> {
    let mut resolved = Vec::new();
    let mut deferred = Vec::new();
    for &entity in scripts {
        let Some(script) =
            elidex_script_element::prepare(dom, entity, Some(document), sandbox_flags)
        else {
            continue;
        };
        let source = match script.source {
            ScriptSource::Inline(text) => Some(text),
            ScriptSource::External(src) => fetch(&src.to_scalar()),
        };
        let Some(source) = source else { continue };
        let list = if script.schedule == ScriptSchedule::AfterParsing {
            &mut deferred
        } else {
            &mut resolved
        };
        list.push(ResolvedScript { source, entity });
    }
    resolved.append(&mut deferred);
    resolved
}

/// Prepare the scripts of a document that is built without a network, and
/// return the inline ones. `scripts` is
/// [`ParseResult::scripts`](elidex_html_parser::ParseResult::scripts).
#[must_use]
pub fn prepare_inline_scripts(
    dom: &mut EcsDom,
    document: Entity,
    scripts: &[Entity],
    sandbox_flags: SandboxingFlagSet,
) -> Vec<ResolvedScript> {
    resolve_scripts(dom, document, scripts, sandbox_flags, |_| None)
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

/// Extract a charset from a `Content-Type` header value.
///
/// Iterates all `;`-separated parameters for a case-insensitive `charset=`
/// prefix (RFC 7231: parameter names are case-insensitive).
/// Returns `None` if no charset parameter is found.
///
/// Note: A similar function exists in `elidex_html_parser::charset::extract_charset_from_content_type`
/// for `<meta>` tag prescan. That version handles quote styles differently and operates
/// on raw byte prescan results. Keeping both avoids a cross-crate dependency for a
/// small function with slightly different input contexts (HTTP header vs. HTML attribute).
fn extract_charset(content_type: &str) -> Option<String> {
    let prefix = "charset=";
    for part in content_type.split(';').skip(1) {
        let trimmed = part.trim();
        if trimmed.len() >= prefix.len() && trimmed[..prefix.len()].eq_ignore_ascii_case(prefix) {
            let value = &trimmed[prefix.len()..];
            return Some(value.trim_matches('"').trim().to_string());
        }
    }
    None
}

/// Create a GET request with no headers or body for the given URL.
fn make_get_request(url: url::Url) -> elidex_net::Request {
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
    let charset_hint = response
        .headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
        .and_then(|(_, v)| extract_charset(v));

    // 2. Parse the HTML with design doc §11.3 progressive degradation
    //    (strict-first, tolerant fallback) and log which tier produced it.
    let parse_result = parse_body(&response.body, charset_hint.as_deref(), &response.url);
    let mut dom = parse_result.dom;
    let document = parse_result.document;

    // 3. Extract and fetch stylesheets.
    // The cascade parses the attached sources with its own property registry.
    for StyleSource { href, entity } in &extract_style_sources(&dom, document) {
        match resolve_and_fetch_text(&response.url, href, network_handle) {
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
        |src| match resolve_and_fetch_text(&response.url, src, network_handle) {
            Ok((js_text, _)) => Some(js_text.into()),
            Err(e) => {
                tracing::warn!(
                    "Failed to fetch script {}: {e}",
                    display_reference(&response.url, src)
                );
                None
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
fn is_ok_status(status: u16) -> bool {
    (200..=299).contains(&status)
}

/// Resolve a potentially relative URL against a base and fetch the response.
///
/// Shared by [`resolve_and_fetch_binary`] and [`resolve_and_fetch_text`].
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
            headers: Vec::new(),
            body: parsed.body,
            url: resolved.clone(),
            version: elidex_net::HttpVersion::H1,
            url_list: vec![resolved],
            is_redirect_tainted: false,
        });
    }
    network_handle
        .fetch_blocking(make_get_request(resolved))
        .map_err(|e| NetError::new(elidex_net::NetErrorKind::Other, e).into())
}

/// Fetch and decode the images of the parsed document and attach each one to its
/// element. An image that fails is logged and left out.
fn load_images(
    dom: &mut EcsDom,
    document: Entity,
    base: &url::Url,
    network_handle: &NetworkHandle,
) {
    let image_sources = extract_image_sources(dom, document);
    for source in &image_sources {
        match resolve_and_fetch_binary(base, &source.src, network_handle) {
            Ok(data) => match decode_image(&data) {
                Ok(image_data) => {
                    let _ = dom.world_mut().insert_one(source.entity, image_data);
                }
                Err(e) => {
                    tracing::warn!(
                        "Failed to decode image {}: {e}",
                        display_reference(base, &source.src)
                    );
                }
            },
            Err(e) => {
                tracing::warn!(
                    "Failed to fetch image {}: {e}",
                    display_reference(base, &source.src)
                );
            }
        }
    }
}

/// The URL that `reference` names, in the form for a log (`elidex_net::display_url`).
/// A reference that does not parse is not repeated: a username and password in it
/// could not be removed.
fn display_reference(base: &url::Url, reference: &str) -> String {
    base.join(reference).map_or_else(
        |_| "an invalid URL".to_owned(),
        |url| elidex_net::display_url(&url).to_string(),
    )
}

/// Resolve a potentially relative URL against a base and fetch its raw bytes.
fn resolve_and_fetch_binary(
    base: &url::Url,
    href: &str,
    network_handle: &NetworkHandle,
) -> Result<Vec<u8>, LoadError> {
    let response = resolve_and_fetch(base, href, network_handle)?;
    if !is_ok_status(response.status) {
        tracing::warn!(
            "HTTP {}: {}",
            response.status,
            elidex_net::display_url(&response.url)
        );
    }
    Ok(response.body.to_vec())
}

/// Decode image bytes into RGBA8 pixel data.
fn decode_image(bytes: &[u8]) -> Result<ImageData, image::ImageError> {
    let img = image::load_from_memory(bytes)?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Ok(ImageData {
        pixels: rgba.into_raw().into(),
        width,
        height,
    })
}

/// Resolve a potentially relative URL against a base and fetch its text
/// content. Returns the decoded text **and** the resolved/final response
/// URL (post-redirect) — the latter is used as `StyleSheet.href` for an
/// external `<link>` stylesheet.
///
/// The text is always decoded as UTF-8, whatever the response, the element or
/// the document says (`#11-external-script-decoded-as-utf8-only`).
fn resolve_and_fetch_text(
    base: &url::Url,
    href: &str,
    network_handle: &NetworkHandle,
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
    // L-10: Log non-UTF-8 sub-resources before lossy conversion.
    if std::str::from_utf8(&response.body).is_err() {
        tracing::debug!(
            "Non-UTF-8 response body for {}, using lossy conversion",
            elidex_net::display_url(&response.url)
        );
    }
    let body = String::from_utf8_lossy(&response.body).into_owned();
    Ok((body, response.url))
}

/// Fetch a single image URL, using a cache to avoid duplicate requests.
///
/// Returns `Some(ImageData)` on success, `None` on failure (logged).
fn fetch_and_cache<S: std::hash::BuildHasher>(
    url_str: &str,
    base: &url::Url,
    network_handle: &NetworkHandle,
    cache: &mut HashMap<String, Arc<ImageData>, S>,
) -> Option<Arc<ImageData>> {
    if let Some(cached) = cache.get(url_str) {
        return Some(Arc::clone(cached));
    }
    match resolve_and_fetch_binary(base, url_str, network_handle) {
        Ok(data) => match decode_image(&data) {
            Ok(image_data) => {
                let arc = Arc::new(image_data);
                cache.insert(url_str.to_string(), Arc::clone(&arc));
                Some(arc)
            }
            Err(e) => {
                tracing::warn!(
                    "Failed to decode background image {}: {e}",
                    display_reference(base, url_str)
                );
                None
            }
        },
        Err(e) => {
            tracing::warn!(
                "Failed to fetch background image {}: {e}",
                display_reference(base, url_str)
            );
            None
        }
    }
}

/// Fetch and attach background images for all elements with `background_lists`.
///
/// Walks all entities with a `ComputedStyle`, checks for URL-based background
/// layers, fetches/decodes images, and inserts `BackgroundImages` components.
/// Uses a URL cache to avoid duplicate fetches (shared with `<img>` images).
pub fn fetch_background_images<S: std::hash::BuildHasher>(
    dom: &mut EcsDom,
    base_url: &url::Url,
    network_handle: &NetworkHandle,
    url_cache: &mut std::collections::HashMap<String, Arc<ImageData>, S>,
) {
    // Collect entities that need background images.
    let mut entities_with_bg = Vec::new();
    {
        let world = dom.world();
        for (entity, style) in &mut world.query::<(Entity, &ComputedStyle)>() {
            if let Some(lists) = &style.background_lists {
                if lists
                    .images
                    .values()
                    .iter()
                    .any(|img| matches!(img, BackgroundImage::Url(_)))
                {
                    entities_with_bg.push((entity, lists.images.clone()));
                }
            }
        }
    }

    for (entity, images) in entities_with_bg {
        let layers: Vec<Option<Arc<ImageData>>> = images
            .values()
            .iter()
            .map(|img| match img {
                BackgroundImage::Url(url_str) => {
                    fetch_and_cache(url_str, base_url, network_handle, url_cache)
                }
                _ => None,
            })
            .collect();

        let _ = dom
            .world_mut()
            .insert_one(entity, BackgroundImages { layers });
    }
}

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
        assert_eq!(doc.scripts[0].source, "42");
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
            |src| (src != "missing").then(|| src.into()),
        )
        .into_iter()
        .map(|script| script.source)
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

    /// A script of a template is prepared with the page, and starts once it or
    /// a clone of it is in the document.
    #[test]
    fn template_script_runs_once_for_each_clone_and_once_itself() {
        for html in both_tiers("<template><script>a</script></template>") {
            let parsed = elidex_html_parser::parse_progressive_str(&html);
            let (mut dom, document) = (parsed.dom, parsed.document);
            let run = |dom: &mut EcsDom, script| {
                let flags = SandboxingFlagSet::unsandboxed();
                prepare_inline_scripts(dom, document, &[script], flags).len()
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
    fn scripts_that_do_not_run_are_left_out() {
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
        let scripts = resolve_scripts(&mut dom, parsed.document, &parsed.scripts, flags, |src| {
            panic!("fetched {src}")
        });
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
        let scripts =
            prepare_inline_scripts(&mut dom, doc, &[script], SandboxingFlagSet::unsandboxed());
        assert_eq!(
            scripts[0].source.units().collect::<Vec<_>>(),
            [39, 0xd83d, 0xde00, 0xd800, 39]
        );
        assert_eq!(scripts[0].source_for_vm(), "'😀�'");
    }

    #[test]
    fn extract_charset_basic() {
        assert_eq!(
            extract_charset("text/html; charset=UTF-8"),
            Some("UTF-8".to_string())
        );
    }

    #[test]
    fn extract_charset_quoted() {
        assert_eq!(
            extract_charset("text/html; charset=\"ISO-8859-1\""),
            Some("ISO-8859-1".to_string())
        );
    }

    #[test]
    fn extract_charset_missing() {
        assert_eq!(extract_charset("text/html"), None);
    }

    #[test]
    fn extract_charset_uppercase() {
        assert_eq!(
            extract_charset("text/html; CHARSET=utf-8"),
            Some("utf-8".to_string())
        );
    }

    #[test]
    fn extract_charset_mixed_case() {
        assert_eq!(
            extract_charset("text/html; Charset=UTF-8"),
            Some("UTF-8".to_string())
        );
    }

    #[test]
    fn extract_charset_second_param() {
        assert_eq!(
            extract_charset("text/html; boundary=something; charset=UTF-8"),
            Some("UTF-8".to_string())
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

    // --- Image decode tests ---

    #[test]
    fn decode_minimal_png() {
        // Valid 1×1 white RGB PNG (69 bytes, generated with correct CRCs).
        let png_bytes: &[u8] = &[
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, // PNG signature
            0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, // IHDR chunk
            0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, // 1×1
            0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53, 0xDE, // 8-bit RGB + CRC
            0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, // IDAT chunk (12 bytes)
            0x78, 0x9C, 0x63, 0xF8, 0xFF, 0xFF, 0x3F, 0x00, // zlib compressed
            0x05, 0xFE, 0x02, 0xFE, 0x0D, 0xEF, 0x46, 0xB8, // + CRC
            0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, // IEND chunk
            0xAE, 0x42, 0x60, 0x82,
        ];
        let result = decode_image(png_bytes);
        assert!(result.is_ok(), "decode failed: {:?}", result.err());
        let img = result.unwrap();
        assert_eq!(img.width, 1);
        assert_eq!(img.height, 1);
        assert_eq!(img.pixels.len(), 4); // 1×1×4 (RGBA8)
    }

    #[test]
    fn decode_minimal_jpeg() {
        // Create a valid 1×1 JPEG using the image crate's encoder.
        let pixel = image::RgbImage::from_pixel(1, 1, image::Rgb([255, 255, 255]));
        let mut buf = std::io::Cursor::new(Vec::new());
        pixel.write_to(&mut buf, image::ImageFormat::Jpeg).unwrap();

        let result = decode_image(buf.get_ref());
        assert!(result.is_ok(), "decode failed: {:?}", result.err());
        let img = result.unwrap();
        assert_eq!(img.width, 1);
        assert_eq!(img.height, 1);
        assert_eq!(img.pixels.len(), 4); // 1×1×4 (RGBA8)
    }

    #[test]
    fn decode_invalid_bytes_fails() {
        let result = decode_image(b"not an image");
        assert!(result.is_err());
    }

    #[test]
    fn decode_empty_bytes_fails() {
        let result = decode_image(b"");
        assert!(result.is_err());
    }
}
