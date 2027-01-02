//! Document loader — fetches a URL and produces a `LoadedDocument`.
//!
//! A load has three steps, and each takes what the one before returns:
//! [`receive_document`] fetches the document, [`DocumentResponse::accept`] decides
//! whether it may be shown where it is embedded, and [`publish_document`] parses it
//! and fetches its style sheets, scripts and images. HTML §7.4.5 has the same order:
//! a response that refuses framing never reaches *loading a document*.

use std::fmt;
use std::sync::Arc;

use elidex_dom_api::{finish_parsed_document, url_environment, ParserBases};
use elidex_ecs::{
    DocumentCspList, DocumentEncoding, EcsDom, ElementNameQuery, EncodingParsedUrl, Entity,
    LinkStylesheet, ParserScripts, ScriptLists, UrlEnvironment,
};
use elidex_net::broker::NetworkHandle;
pub(super) use elidex_net::make_get_request;
use elidex_net::{CredentialsMode, NetError, RequestMode};
#[cfg(test)]
use elidex_plugin::DomString;
use elidex_plugin::{CspList, SandboxingFlagSet, SecurityOrigin};
use elidex_script_element::{response_mime, script_text, CrossOrigin, ScriptOptions};
use elidex_script_element::{ActiveDocument, ReadyScript, ScriptResult, ScriptSource};

use crate::document_scheme::{document_scheme, DocumentScheme};
use crate::image_requests::load_images;
use crate::resource::{extract_style_sources, StyleSource};

/// HTML §2.5.1, create a potential-CORS request, steps 1–4.
pub(crate) fn potential_cors_settings(state: CrossOrigin) -> (RequestMode, CredentialsMode) {
    match state {
        CrossOrigin::Missing => (RequestMode::NoCors, CredentialsMode::Include),
        CrossOrigin::Anonymous => (RequestMode::Cors, CredentialsMode::SameOrigin),
        CrossOrigin::UseCredentials => (RequestMode::Cors, CredentialsMode::Include),
    }
}

/// Outcome of an initial stylesheet fetch, awaiting the document's script runtime.
pub struct StylesheetCompletion {
    /// Link and original request attribute, before redirects.
    pub source: StyleSource,
    /// Whether the loader attached a stylesheet to this link.
    pub loaded: bool,
    alternate: bool,
}

impl StylesheetCompletion {
    /// Initial scripts or an earlier link handler can detach or repurpose this link.
    #[must_use]
    pub fn is_current(&self, dom: &EcsDom, document: Entity) -> bool {
        self.source.is_current(dom, document, self.alternate)
    }
}

/// A fully loaded document with parsed DOM and resolved sub-resources.
pub struct LoadedDocument {
    /// The ECS DOM tree.
    pub dom: EcsDom,
    /// The document root entity.
    pub document: Entity,
    /// Initial link outcomes in fetch order.
    pub stylesheet_completions: Vec<StylesheetCompletion>,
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

/// Which client can fetch the parser's async scripts (HTML §4.12.1.1
/// prepare 37.2). Only a document published without a client needs the
/// loader to fetch these scripts before publication.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AsyncScriptFetch {
    BeforePublication,
    AfterPublication,
}

/// Prepare in parser order, preserving the base URL at each element.
fn resolve_scripts(
    dom: &mut EcsDom,
    document: Entity,
    scripts: &[Entity],
    sandbox_flags: SandboxingFlagSet,
    bases: &ParserBases,
    timing: AsyncScriptFetch,
    mut fetch: impl FnMut(&str, &ScriptOptions) -> Option<(ScriptResult, bool)>,
) {
    let mut parser = ParserScripts::default();
    for &entity in scripts {
        let active = ActiveDocument {
            document,
            environment: Arc::clone(bases.for_element(dom, entity)),
        };
        let Some(script) = elidex_script_element::prepare(dom, entity, Some(active), sandbox_flags)
        else {
            continue;
        };
        let (result, muted_errors) = match script.source {
            ScriptSource::Inline(text) => (ScriptResult::Inline(text), false),
            ScriptSource::External(src, _) if src.is_empty() => {
                (ScriptResult::PreparationError, false)
            }
            ScriptSource::External(src, options) => {
                let src = src.to_scalar();
                if timing == AsyncScriptFetch::AfterPublication
                    && script.schedule == elidex_script_element::ScriptSchedule::AsSoonAsPossible
                {
                    match options.resolve(&src) {
                        Ok(url) => {
                            elidex_script_element::ParserAsync::Unsent(url, options).store(
                                dom,
                                &mut parser,
                                entity,
                            );
                            continue;
                        }
                        Err(_) => (ScriptResult::PreparationError, false),
                    }
                } else {
                    let Some(result) = fetch(&src, &options) else {
                        continue;
                    };
                    result
                }
            }
        };
        ReadyScript::new(result, muted_errors).store_parser_result(
            dom,
            &mut parser,
            entity,
            script.schedule,
        );
    }
    if let Ok(mut lists) = dom.world().get::<&mut ScriptLists>(document) {
        lists.parser = Some(parser);
        return;
    }
    let _ = dom.world_mut().insert_one(
        document,
        ScriptLists {
            parser: Some(parser),
            ..ScriptLists::default()
        },
    );
}

/// Prepare the scripts of a document that is built without a network, and
/// store inline scripts and preparation errors. The URL is resolved even
/// when the embedding does not fetch subresources. `scripts` is
/// [`ParseResult::scripts`](elidex_html_parser::ParseResult::scripts).
///
/// Call after [`finish_parsed_document`], with the same `document_url`.
pub fn prepare_inline_scripts(
    dom: &mut EcsDom,
    document: Entity,
    scripts: &[Entity],
    sandbox_flags: SandboxingFlagSet,
    document_url: &url::Url,
) {
    let bases = ParserBases::new(dom, document, document_url);
    let fetch = |src: &str, options: &ScriptOptions| {
        options
            .resolve(src)
            .is_err()
            .then_some((ScriptResult::PreparationError, false))
    };
    resolve_scripts(
        dom,
        document,
        scripts,
        sandbox_flags,
        &bases,
        AsyncScriptFetch::BeforePublication,
        fetch,
    );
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
    let parse_result = elidex_html_parser::parse_progressive(
        elidex_html_parser::ParseDocumentOptions::PAGE,
        body,
        charset_hint,
    );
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
    receive_navigation(url, request, network_handle, None)
}

/// Receive a document using the authority supplied by its top-level owner.
///
/// # Errors
/// See [`receive_document`] for scheme and transport errors.
pub fn receive_navigation(
    url: &url::Url,
    request: Option<elidex_net::Request>,
    network_handle: &NetworkHandle,
    navigation: Option<elidex_net::broker::RootNavigation>,
) -> Result<DocumentResponse, LoadError> {
    if document_scheme(url) != DocumentScheme::Fetched {
        return Err(LoadError::UnsupportedScheme(url.scheme().to_owned()));
    }
    let req = request.unwrap_or_else(|| make_get_request(url.clone()));
    let response = match navigation {
        Some(key) => network_handle.fetch_root_document(req, key),
        None => network_handle.fetch_blocking(req),
    }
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
/// The caller supplies the new document origin after applying sandbox
/// and credentialless rules to the final URL.
///
/// Sub-resource fetch errors are logged and skipped (the page still loads).
#[must_use]
pub fn publish_document(
    accepted: AcceptedResponse,
    network_handle: &NetworkHandle,
    sandbox_flags: SandboxingFlagSet,
    origin: &SecurityOrigin,
    timing: AsyncScriptFetch,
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
    if let Some(encoding) = parse_result.encoding.and_then(DocumentEncoding::from_label) {
        let _ = dom.world_mut().insert_one(document, encoding);
    }
    let policies = CspList::of_response(&response.headers, &response.url);
    let _ = dom
        .world_mut()
        .insert_one(document, DocumentCspList(policies));
    finish_parsed_document(&mut dom, document, None, &response.url);
    let bases = ParserBases::new(&dom, document, &response.url);

    // 3. Extract and fetch stylesheets.
    // The cascade parses the attached sources with its own property registry.
    let mut stylesheet_completions = Vec::new();
    for source in extract_style_sources(&dom, document) {
        let StyleSource { href, entity } = &source;
        let environment = bases.for_element(&dom, *entity);
        let crossorigin = source.crossorigin(&dom);
        let destination = TextDestination::Style(environment, crossorigin, origin);
        let loaded = match resolve_and_fetch_text(href, network_handle, destination) {
            Ok(FetchedText {
                text: css_text,
                url: sheet_url,
                cors_cross_origin,
            }) => {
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
                        origin_clean: !cors_cross_origin,
                        source: css_text.into(),
                        href: sheet_url.to_string(),
                        version: 1,
                    },
                ) {
                    tracing::warn!(
                        "Failed to attach loaded stylesheet for {}: {e}",
                        display_parsed(environment.parse(href))
                    );
                    false
                } else {
                    true
                }
            }
            // HTML §4.2.4.3: create a link request step 3 returns null,
            // so default fetch and process stops at step 3 without an event.
            Err(LoadError::InvalidUrl(_)) => continue,
            Err(e) => {
                tracing::warn!(
                    "Failed to fetch stylesheet {}: {e}",
                    display_parsed(environment.parse(href))
                );
                false
            }
        };
        if let Some(alternate) = source.notification_alternate(&dom) {
            stylesheet_completions.push(StylesheetCompletion {
                source,
                loaded,
                alternate,
            });
        }
    }

    // 4. Prepare scripts and fetch those that need the loader.
    resolve_scripts(
        &mut dom,
        document,
        &parse_result.scripts,
        sandbox_flags,
        &bases,
        timing,
        |src, options| {
            let destination = TextDestination::Script(options, origin);
            match resolve_and_fetch_text(src, network_handle, destination) {
                Ok(script) => Some((
                    ScriptResult::External(script.text.into()),
                    script.cors_cross_origin,
                )),
                Err(LoadError::InvalidUrl(_)) => Some((ScriptResult::PreparationError, false)),
                Err(e) => {
                    tracing::warn!(
                        "Failed to fetch script {}: {e}",
                        display_parsed(options.resolve(src))
                    );
                    Some((ScriptResult::FetchError, false))
                }
            }
        },
    );

    // 5. Extract and fetch images.
    load_images(&mut dom, document, &bases, network_handle);

    // 6. Extract manifest URL (<link rel="manifest">).
    let environment = url_environment(&dom, document, &response.url);
    let manifest_url = extract_manifest_url(&dom, document, &environment);

    LoadedDocument {
        dom,
        document,
        stylesheet_completions,
        url: response.url,
        redirected: response.redirected,
        manifest_url,
    }
}

/// Extract `<link rel="manifest" href="...">` URL from the DOM.
///
/// Per W3C Web App Manifest: only the first `<link rel="manifest">` is used.
fn extract_manifest_url(
    dom: &EcsDom,
    document: Entity,
    environment: &UrlEnvironment,
) -> Option<url::Url> {
    use elidex_ecs::Attributes;

    // BFS to preserve document order (first <link rel="manifest"> wins per spec).
    let mut queue = std::collections::VecDeque::from(dom.children(document));
    while let Some(entity) = queue.pop_front() {
        queue.extend(dom.children(entity));

        if !dom.matches_element_name(entity, ElementNameQuery::Html("link")) {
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
                if let Ok(url) = environment.parse(&href.to_scalar()) {
                    return Some(url.into_url());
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

mod link;

fn fetch_url(
    request: elidex_net::Request,
    network_handle: &NetworkHandle,
) -> Result<(elidex_net::Response, url::Url, elidex_net::RequestMode), LoadError> {
    let resolved = request.url.clone();
    if resolved.scheme() == "data" {
        return Ok((
            elidex_net::data_url::response(&resolved)?,
            resolved,
            request.mode,
        ));
    }
    let mode = request.mode;
    network_handle
        .fetch_blocking(request)
        .map(|response| (response, resolved, mode))
        .map_err(|e| NetError::new(elidex_net::NetErrorKind::Other, e).into())
}

/// The URL that a reference was parsed to, in the form for a log (`elidex_net::display_url`).
/// A reference that does not parse is not repeated: a username and password in it
/// could not be removed.
pub(super) fn display_parsed(parsed: Result<EncodingParsedUrl, url::ParseError>) -> String {
    parsed.map_or_else(
        |_| "an invalid URL".to_owned(),
        |url| elidex_net::display_url(url.as_url()).to_string(),
    )
}

#[derive(Clone, Copy)]
enum TextDestination<'a> {
    Style(&'a UrlEnvironment, CrossOrigin, &'a SecurityOrigin),
    Script(&'a ScriptOptions, &'a SecurityOrigin),
}

struct FetchedText {
    text: String,
    url: url::Url,
    cors_cross_origin: bool,
}

/// Encoding-parse a reference in the environment of `destination` and fetch its text
/// content. Returns the decoded text **and** the resolved/final response
/// URL (post-redirect) — the latter is used as `StyleSheet.href` for an
/// external `<link>` stylesheet.
///
/// Stylesheets still use UTF-8. Classic scripts use their prepared encoding as fallback.
fn resolve_and_fetch_text(
    href: &str,
    network_handle: &NetworkHandle,
    destination: TextDestination<'_>,
) -> Result<FetchedText, LoadError> {
    let (response, request_url, mode) = match destination {
        TextDestination::Style(environment, state, origin) => {
            let request = link::request(environment, href, state, origin)?;
            fetch_url(request, network_handle)?
        }
        TextDestination::Script(options, origin) => {
            let url = options
                .resolve(href)
                .map_err(|e| LoadError::InvalidUrl(e.to_string()))?;
            fetch_url(options.request(url, origin), network_handle)?
        }
    };
    // HTML §8.1.4.2 fetch a classic script, step 5.2, and §4.2.4.3
    // default fetch and process the linked resource, step 6.2.
    if !is_ok_status(response.status) {
        return Err(NetError::new(
            elidex_net::NetErrorKind::Other,
            format!("HTTP {}", response.status),
        )
        .into());
    }
    let (TextDestination::Script(_, origin) | TextDestination::Style(_, _, origin)) = destination;
    let cors_cross_origin = response.is_cors_cross_origin(origin, &request_url, mode);
    if let TextDestination::Script(options, _) = destination {
        let text = script_text(options.encoding, &response).ok_or_else(|| {
            NetError::new(
                elidex_net::NetErrorKind::Other,
                "unusable classic script response",
            )
        })?;
        return Ok(FetchedText {
            cors_cross_origin,
            text,
            url: response.url,
        });
    }
    // L-10: Log non-UTF-8 stylesheets before lossy conversion.
    if std::str::from_utf8(&response.body).is_err() {
        tracing::debug!(
            "Non-UTF-8 response body for {}, using lossy conversion",
            elidex_net::display_url(&response.url)
        );
    }
    let body = String::from_utf8_lossy(&response.body).into_owned();
    Ok(FetchedText {
        text: body,
        url: response.url,
        cors_cross_origin,
    })
}

#[cfg(test)]
mod base_tests;
#[cfg(test)]
mod classic_tests;
#[cfg(test)]
mod resource_wide_tests;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod link_tests;
