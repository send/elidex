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
    let origin = host.script_origin();
    let request = options.request(url.clone(), &origin);
    let dom = host.dom();
    if let Ok(mut state) = dom.world().get::<&mut elidex_ecs::ScriptState>(entity) {
        state.preparation_document = Some(document);
    }
    let pending = Pending {
        origin,
        url,
        mode: request.mode,
        options,
    };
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
    result: Result<elidex_net::Response, elidex_net::broker::FetchFailure>,
) {
    let dom = host.dom();
    if matches!(result, Err(elidex_net::broker::FetchFailure::Retired)) {
        let Ok(mut lists) = dom.world().get::<&mut elidex_ecs::ScriptLists>(document) else {
            return;
        };
        let waiting = std::mem::take(&mut lists.as_soon_as_possible);
        let ordered = std::mem::take(&mut lists.in_order);
        drop(lists);
        for script in waiting.into_iter().chain(ordered) {
            take_pending(dom, script);
            let _ = dom.world_mut().remove_one::<crate::ResolvedScript>(script);
        }
        return;
    }
    let Some((prepared, pending)) = take_pending(dom, entity) else {
        if !dom.contains(entity) {
            if let Ok(mut lists) = dom.world().get::<&mut elidex_ecs::ScriptLists>(document) {
                lists.as_soon_as_possible.remove(&entity);
            }
            run_ready(host, document);
        }
        return;
    };
    if prepared != document {
        return;
    }
    let Ok(mut lists) = dom.world().get::<&mut elidex_ecs::ScriptLists>(document) else {
        return;
    };
    let immediate = lists.as_soon_as_possible.remove(&entity);
    drop(lists);
    let (result, muted_errors) = result
        .ok()
        .and_then(|response| {
            let text = pending.options.decode(&response)?;
            Some((
                crate::ScriptResult::External(text.into()),
                response.is_cors_cross_origin(&pending.origin, &pending.url, pending.mode),
            ))
        })
        .unwrap_or((crate::ScriptResult::FetchError, false));
    drop(pending);
    let script = crate::ResolvedScript {
        document,
        entity,
        result,
        muted_errors,
    };
    if immediate {
        script.execute(host);
    } else if dom.world_mut().insert_one(entity, script).is_ok() {
        run_ready(host, document);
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
        if !dom.world().satisfies::<&crate::ResolvedScript>(first) {
            return;
        }
        lists.running_ordered = true;
        drop(lists);
        let script = dom
            .world_mut()
            .remove_one::<crate::ResolvedScript>(first)
            .expect("the front script has a result");
        script.execute(host);
        let Ok(mut lists) = host
            .dom()
            .world()
            .get::<&mut elidex_ecs::ScriptLists>(document)
        else {
            return;
        };
        lists.running_ordered = false;
        if lists.in_order.front() != Some(&first) {
            return;
        }
        lists.in_order.pop_front();
    }
}

fn take_pending(dom: &mut EcsDom, entity: Entity) -> Option<(Entity, Pending)> {
    let pending = dom.world_mut().remove_one::<Pending>(entity).ok()?;
    let document = dom
        .world()
        .get::<&mut elidex_ecs::ScriptState>(entity)
        .ok()?
        .preparation_document
        .take()?;
    Some((document, pending))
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
