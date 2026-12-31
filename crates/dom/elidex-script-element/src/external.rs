//! HTML §8.1.4.2, fetch a classic script.

use crate::ScriptEncoding;
use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::DomString;
use url::Url;

/// Extract a MIME type from a response header list.
#[must_use]
pub fn response_mime(headers: &[(String, String)]) -> Option<elidex_plugin::MimeType> {
    elidex_plugin::MimeType::extract(
        headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("content-type"))
            .map(|(_, value)| value),
    )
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CrossOrigin {
    #[default]
    Missing,
    Anonymous,
    UseCredentials,
}

/// HTML §4.12.1.1, prepare steps 25–34. Later attribute edits cannot
/// alter the inputs to this fetch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScriptOptions {
    pub encoding: ScriptEncoding,
    pub document_encoding: ScriptEncoding,
    pub crossorigin: CrossOrigin,
    pub nonce: DomString,
    pub integrity: DomString,
    pub referrer_policy: DomString,
    pub fetch_priority: DomString,
    pub parser_inserted: bool,
}

impl ScriptOptions {
    pub(crate) fn capture(
        dom: &EcsDom,
        document: Entity,
        element: Entity,
        parser_inserted: bool,
    ) -> Self {
        let attr = |name: &str| dom.get_attribute(element, name);
        let crossorigin = match attr("crossorigin") {
            None => CrossOrigin::Missing,
            Some(v)
                if v.as_scalar()
                    .is_some_and(|v| v.eq_ignore_ascii_case("use-credentials")) =>
            {
                CrossOrigin::UseCredentials
            }
            Some(_) => CrossOrigin::Anonymous,
        };
        Self {
            encoding: ScriptEncoding::prepare(
                dom,
                document,
                attr("charset").as_ref().and_then(DomString::as_scalar),
            ),
            document_encoding: ScriptEncoding::prepare(dom, document, None),
            crossorigin,
            nonce: dom.element_nonce(element),
            integrity: attr("integrity").unwrap_or_default(),
            referrer_policy: attr("referrerpolicy").unwrap_or_default(),
            fetch_priority: attr("fetchpriority").unwrap_or_default(),
            parser_inserted,
        }
    }

    /// HTML §2.4.2, encoding-parsing a URL, steps 2–5.
    ///
    /// # Errors
    /// Returns the URL parser's error for an invalid reference.
    pub fn resolve(&self, base: &Url, src: &str) -> Result<Url, url::ParseError> {
        Url::options()
            .base_url(Some(base))
            .encoding_override(Some(&|query| encode_query(self.document_encoding, query)))
            .parse(src)
    }

    /// HTML §8.1.4.2 and §2.5.4. Both paths use the preparation document's origin.
    /// Without `crossorigin`, classic scripts use `SameOrigin` pending X47.
    /// HTML #create-a-potential-cors-request step 3 specifies `Include`.
    #[must_use]
    pub fn request(&self, url: Url, origin: &elidex_plugin::SecurityOrigin) -> elidex_net::Request {
        use elidex_net::{CredentialsMode, RequestMode};
        let (mode, credentials) = match self.crossorigin {
            CrossOrigin::Missing => (RequestMode::NoCors, CredentialsMode::SameOrigin),
            CrossOrigin::Anonymous => (RequestMode::Cors, CredentialsMode::SameOrigin),
            CrossOrigin::UseCredentials => (RequestMode::Cors, CredentialsMode::Include),
        };
        elidex_net::Request {
            origin: Some(origin.clone()),
            mode,
            credentials,
            ..elidex_net::make_get_request(url)
        }
    }

    /// HTML §8.1.4.2 fetch a classic script, steps 5.2–5.5.
    #[must_use]
    pub fn decode(&self, response: &elidex_net::Response) -> Option<String> {
        let mime = response_mime(&response.headers);
        if !(200..=299).contains(&response.status) || blocked_script(response, mime.as_ref()) {
            return None;
        }
        let charset = mime.as_ref().and_then(|m| m.parameter("charset"));
        Some(self.encoding.decode(&response.body, charset))
    }
}

/// The pending result belongs to the element, even after removal from the tree.
struct Pending {
    origin: elidex_plugin::SecurityOrigin,
    url: Url,
    mode: elidex_net::RequestMode,
    options: Box<ScriptOptions>,
}

pub(crate) fn start(
    host: &mut impl crate::ScriptHost,
    document: Entity,
    entity: Entity,
    src: &DomString,
    options: Box<ScriptOptions>,
    schedule: crate::ScriptSchedule,
) {
    if src.is_empty() {
        host.queue_error(entity);
        return;
    }
    let Ok(url) = options.resolve(&host.base_url(), &src.to_scalar()) else {
        host.queue_error(entity);
        return;
    };
    submit(host, document, entity, url, options, schedule);
}

fn submit(
    host: &mut impl crate::ScriptHost,
    document: Entity,
    entity: Entity,
    url: Url,
    options: Box<ScriptOptions>,
    schedule: crate::ScriptSchedule,
) {
    let origin = host.script_origin();
    let request = options.request(url.clone(), &origin);
    let pending = Pending {
        origin,
        url,
        mode: request.mode,
        options,
    };
    let dom = host.dom();
    if dom.world_mut().insert_one(entity, pending).is_err() {
        return;
    }
    // Insertions::take leaves the document's lists in place.
    let Ok(mut lists) = dom.world().get::<&mut elidex_ecs::ScriptLists>(document) else {
        return;
    };
    if schedule == crate::ScriptSchedule::InOrderAsSoonAsPossible {
        lists.in_order.push_back(entity);
    } else {
        lists.as_soon_as_possible.insert(entity);
    }
    drop(lists);
    host.fetch_script(entity, request);
}

/// HTML §4.12.1.1, prepare step 37. The element holds its result until
/// all earlier ordered scripts have run.
pub fn settle(
    host: &mut impl crate::ScriptHost,
    document: Entity,
    entity: Entity,
    result: Option<elidex_net::Response>,
) {
    let dom = host.dom();
    let Ok(pending) = dom.world_mut().remove_one::<Pending>(entity) else {
        if !dom.contains(entity) {
            if let Ok(mut lists) = dom.world().get::<&mut elidex_ecs::ScriptLists>(document) {
                lists.as_soon_as_possible.remove(&entity);
            }
            run_ready(host, document);
        }
        return;
    };
    let immediate = dom
        .world()
        .get::<&elidex_ecs::ScriptLists>(document)
        .is_ok_and(|lists| lists.as_soon_as_possible.contains(&entity));
    let (result, muted_errors) = result
        .and_then(|response| {
            let text = pending.options.decode(&response)?;
            Some((
                crate::ScriptResult::External(text.into()),
                response.is_cors_cross_origin(&pending.origin, &pending.url, pending.mode),
            ))
        })
        .unwrap_or((crate::ScriptResult::FetchError, false));
    let ready = crate::ReadyScript::new(result, muted_errors);
    drop(pending);
    if dom.world_mut().insert_one(entity, ready).is_ok() {
        if immediate {
            run_async(host, document, entity);
        } else {
            run_ready(host, document);
        }
    }
}

/// HTML §4.12.1.1 prepare 37.2. Keep the element in the set through
/// execution and event dispatch, including any reentrant script.
pub(crate) fn run_async(host: &mut impl crate::ScriptHost, document: Entity, entity: Entity) {
    if !host
        .dom()
        .world()
        .get::<&elidex_ecs::ScriptLists>(document)
        .is_ok_and(|lists| lists.as_soon_as_possible.contains(&entity))
    {
        return;
    }
    crate::execute_ready(host, document, entity);
    if let Ok(mut lists) = host
        .dom()
        .world()
        .get::<&mut elidex_ecs::ScriptLists>(document)
    {
        lists.as_soon_as_possible.remove(&entity);
    }
}

/// State between preparation and the parser reaching this script.
/// A document without a client after publication already has its result.
pub enum ParserAsync {
    Unsent(Url, Box<ScriptOptions>),
    Fetched,
}

impl ParserAsync {
    /// Keep the original URL even if an earlier script changes the base.
    pub fn store(self, dom: &mut EcsDom, parser: &mut elidex_ecs::ParserScripts, entity: Entity) {
        if dom.world_mut().insert_one(entity, self).is_ok() {
            parser.ordinary.push(entity);
        }
    }
}

/// HTML §4.12.1.1 prepare 37–38. Consume each parser notification once.
pub(crate) fn parser_step(
    host: &mut impl crate::loading::DocumentHost,
    document: Entity,
    entity: Entity,
) {
    let notification = host.dom().world_mut().remove_one::<ParserAsync>(entity);
    match notification {
        Ok(ParserAsync::Unsent(url, options)) => {
            submit(
                host,
                document,
                entity,
                url,
                options,
                crate::ScriptSchedule::AsSoonAsPossible,
            );
        }
        Ok(ParserAsync::Fetched) => {
            let Ok(mut lists) = host
                .dom()
                .world()
                .get::<&mut elidex_ecs::ScriptLists>(document)
            else {
                return;
            };
            lists.as_soon_as_possible.insert(entity);
            drop(lists);
            host.queue_parser_result(document, entity);
        }
        Err(_) => {
            if crate::execute_ready(host, document, entity) {
                host.checkpoint();
            }
        }
    }
}

/// Discard this document's outstanding requests and buffered results.
/// Only the outer runner releases the executing head, even if its entity
/// was destroyed during evaluation.
pub fn retire_scripts(dom: &mut EcsDom, document: Entity) {
    let Ok(mut lists) = dom.world().get::<&mut elidex_ecs::ScriptLists>(document) else {
        return;
    };
    let keep = usize::from(lists.running_ordered);
    let retired = lists.in_order.split_off(keep);
    let immediate = std::mem::take(&mut lists.as_soon_as_possible);
    drop(lists);
    for node in retired.into_iter().chain(immediate) {
        let _ = dom.world_mut().remove_one::<Pending>(node);
        let _ = dom.world_mut().remove_one::<crate::ReadyScript>(node);
    }
}

// HTML §4.12.1.1 prepare 37.3.3.2. Keep the executing element at the
// front until the call returns. A detached element is still executable.
fn run_ready(host: &mut impl crate::ScriptHost, document: Entity) {
    loop {
        let dom = host.dom();
        let Ok(mut lists) = dom.world().get::<&mut elidex_ecs::ScriptLists>(document) else {
            return;
        };
        if lists.running_ordered {
            return;
        }
        let Some(&first) = lists.in_order.front() else {
            return;
        };
        if !dom.contains(first) {
            lists.in_order.pop_front();
            continue;
        }
        if !dom.world().satisfies::<&crate::ReadyScript>(first) {
            return;
        }
        lists.running_ordered = true;
        drop(lists);
        crate::execute_ready(host, document, first);
        let Ok(mut lists) = host
            .dom()
            .world()
            .get::<&mut elidex_ecs::ScriptLists>(document)
        else {
            return;
        };
        debug_assert_eq!(lists.in_order.front(), Some(&first));
        lists.in_order.pop_front();
        lists.running_ordered = false;
    }
}

// URL §1.3 percent-encode after encoding, step 7.4. The URL parser
// percent-encodes ordinary bytes, including a literal '#'. Escape only
// the generated reference here so literal '&' and ';' keep their meaning.
fn encode_query(encoding: ScriptEncoding, mut query: &str) -> std::borrow::Cow<'_, [u8]> {
    use encoding_rs::EncoderResult;
    use std::io::Write;

    if encoding.0.output_encoding() == encoding_rs::UTF_8 {
        return std::borrow::Cow::Borrowed(query.as_bytes());
    }
    let mut encoder = encoding.0.new_encoder();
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
    std::borrow::Cow::Owned(bytes)
}
