//! Fetch §2.2.6. Only filtered replies reach a destination.
use super::super::cors::{classify_response_type, CorsOutcome, FetchCorsMeta};
use super::super::request_response::{RequestCredentials, ResponseType};

pub(in crate::vm::host) struct FilteredResponse {
    pub(super) status: u16,
    pub(super) status_message: std::borrow::Cow<'static, [u8]>,
    pub(super) headers: Vec<(String, String)>,
    pub(super) body: Option<bytes::Bytes>,
    pub(super) url: Option<String>,
    pub(super) redirected: bool,
    pub(super) response_type: ResponseType,
}

pub(in crate::vm::host) fn filter_reply(
    result: Result<elidex_net::Response, String>,
    meta: Option<&FetchCorsMeta>,
) -> Result<FilteredResponse, String> {
    let response = result?;
    // Missing metadata must never turn a CORS response into a basic one.
    let meta = meta.ok_or("missing CORS metadata for pending fetch (internal invariant)")?;
    let include = meta.credentials == RequestCredentials::Include;
    let CorsOutcome::Ok(classification) = classify_response_type(
        meta.request_origin.as_ref(),
        &meta.request_url,
        meta.request_mode,
        meta.redirect_mode,
        &response.url,
        response.status,
        &response.headers,
        response.is_redirect_tainted,
        include,
    ) else {
        return Err("CORS check failed (no matching Access-Control-Allow-Origin)".into());
    };
    let response_type = classification.response_type;
    let redirected = response_type != ResponseType::Opaque && response.url_list.len() > 1;
    if classification.opaque_shape {
        return Ok(FilteredResponse {
            status: 0,
            status_message: std::borrow::Cow::Borrowed(&[]),
            headers: Vec::new(),
            body: None,
            url: None,
            redirected,
            response_type,
        });
    }
    let mut headers = response.headers;
    if response_type == ResponseType::Basic {
        headers.retain(|(name, _)| !elidex_api_fetch::is_forbidden_response_header(name));
    } else if response_type == ResponseType::Cors {
        headers = elidex_api_fetch::filter_headers_for_cors_response(include, headers);
    }
    // Fetch §5.5 excludes the fragment from the exposed URL.
    // Serialize without mutating the URL. set_fragment(None) can also
    // strip trailing spaces from an opaque path.
    let end = response.url[..url::Position::AfterQuery].len();
    let mut url = String::from(response.url);
    url.truncate(end);
    Ok(FilteredResponse {
        status: response.status,
        status_message: response.status_message,
        headers,
        body: (!matches!(response.status, 204 | 205 | 304)).then_some(response.body),
        url: Some(url),
        redirected,
        response_type,
    })
}

#[cfg(test)]
mod tests {
    use super::super::super::request_response::{RedirectMode, RequestMode};
    use super::*;
    use elidex_net::{HttpVersion, Response};
    use elidex_plugin::SecurityOrigin;
    use url::Url;

    fn pair(target: &str) -> (FetchCorsMeta, Response) {
        let origin = Url::parse("https://a.test/").unwrap();
        let url = Url::parse(target).unwrap();
        (
            FetchCorsMeta {
                request_origin: Some(SecurityOrigin::from_url(&origin)),
                request_url: url.clone(),
                request_mode: RequestMode::Cors,
                redirect_mode: RedirectMode::Follow,
                credentials: RequestCredentials::SameOrigin,
            },
            Response {
                status: 200,
                headers: vec![
                    ("SeT-Cookie".into(), "a=b".into()),
                    ("X".into(), "one".into()),
                    ("X".into(), "two".into()),
                ],
                body: bytes::Bytes::new(),
                url: url.clone(),
                url_list: vec![origin, url],
                version: HttpVersion::H1,
                encoded_size: None,
                status_message: std::borrow::Cow::Borrowed(b"Custom"),
                is_redirect_tainted: false,
            },
        )
    }

    #[test]
    fn filtered_basic_preserves_duplicates_and_empty_bodies() {
        for status in [200, 204, 205, 304] {
            let (meta, mut raw) = pair("https://a.test/f?q#frag");
            raw.status = status;
            let reply = filter_reply(Ok(raw), Some(&meta)).unwrap();
            assert_eq!(reply.status_message.as_ref(), b"Custom");
            assert_eq!(
                reply.headers,
                [("X".into(), "one".into()), ("X".into(), "two".into())]
            );
            assert_eq!(reply.url.unwrap(), "https://a.test/f?q");
            assert!(reply.redirected);
            assert_eq!(reply.body, (status == 200).then(bytes::Bytes::new));
        }
    }

    #[test]
    fn filtered_cors_applies_credentialed_wildcard_rule() {
        for (include, expose, visible) in
            [(false, "*", true), (true, "*", false), (true, "X", true)]
        {
            let (mut meta, mut raw) = pair("https://b.test/");
            if include {
                meta.credentials = RequestCredentials::Include;
            }
            raw.headers.extend([
                (
                    "Access-Control-Allow-Origin".into(),
                    "https://a.test".into(),
                ),
                ("Access-Control-Allow-Credentials".into(), "true".into()),
                ("Access-Control-Expose-Headers".into(), expose.into()),
            ]);
            let reply = filter_reply(Ok(raw), Some(&meta)).unwrap();
            assert_eq!(reply.status_message.as_ref(), b"Custom");
            assert_eq!(
                reply.headers.iter().filter(|(n, _)| n == "X").count(),
                if visible { 2 } else { 0 }
            );
            assert!(!reply
                .headers
                .iter()
                .any(|(n, _)| n.eq_ignore_ascii_case("set-cookie")));
        }
    }

    #[test]
    fn manual_redirect_preserves_non_redirect_status_messages() {
        for status in 300..400 {
            let (mut meta, mut raw) = pair("https://a.test/x");
            meta.redirect_mode = RedirectMode::Manual;
            raw.status = status;
            let reply = filter_reply(Ok(raw), Some(&meta)).unwrap();
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                assert!(reply.status_message.is_empty(), "{status}");
                assert_eq!(reply.status, 0);
            } else {
                assert_eq!(reply.status_message.as_ref(), b"Custom", "{status}");
                assert_eq!(reply.status, status);
            }
        }
    }

    #[test]
    fn opaque_and_manual_redirect_drop_payload() {
        for manual in [false, true] {
            let (mut meta, mut raw) = pair("https://b.test/");
            raw.body = bytes::Bytes::from_static(b"test");
            if manual {
                meta.redirect_mode = RedirectMode::Manual;
                raw.status = 302;
            } else {
                meta.request_mode = RequestMode::NoCors;
            }
            let reply = filter_reply(Ok(raw), Some(&meta)).unwrap();
            assert!(reply.headers.is_empty() && reply.body.is_none() && reply.url.is_none());
            assert_eq!(reply.status, 0);
            assert!(reply.status_message.is_empty());
            assert_eq!(reply.redirected, manual);
        }
    }

    #[test]
    fn failures_do_not_expose_a_response() {
        let (meta, raw) = pair("https://b.test/");
        assert!(filter_reply(Ok(raw), Some(&meta)).is_err());
        assert!(filter_reply(Ok(pair("https://a.test/").1), None).is_err());
        assert!(matches!(filter_reply(Err("offline".into()),None), Err(msg) if msg=="offline"));
    }
}
