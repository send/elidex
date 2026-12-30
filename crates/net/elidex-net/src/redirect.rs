//! HTTP redirect tracking with SSRF re-validation.
//!
//! Follows 301, 302, 303, 307, and 308 redirects up to a configurable
//! maximum (default: 20). Each redirect target is validated against SSRF
//! rules before connecting.

use crate::error::{NetError, NetErrorKind};
use crate::preflight::{run_preflight_with_wire_mode, PreflightCache};
use crate::transport::HttpTransport;
use crate::{CredentialsMode, RedirectMode, Request, RequestMode, Response};
use bytes::Bytes;
use elidex_plugin::SecurityOrigin;

/// Fetch §§2.2.5 and 4.1. Response tainting and redirect-taint
/// have distinct transitions. The request retains its source origin
/// for Location checks and cookie policy.
pub(crate) struct CorsState {
    credentials: CredentialsMode,
    origin: Option<SecurityOrigin>,
    cors: bool,
    redirect_tainted: bool,
}

impl CorsState {
    fn new(request: &Request) -> Result<Self, NetError> {
        let origin =
            if request.mode == RequestMode::Cors {
                Some(request.origin.clone().ok_or_else(|| {
                    NetError::new(NetErrorKind::CorsBlocked, "missing CORS origin")
                })?)
            } else {
                None
            };
        Ok(Self {
            credentials: request.credentials,
            cors: origin
                .as_ref()
                .is_some_and(|source| !source.same_origin_with_url(&request.url)),
            origin,
            redirect_tainted: false,
        })
    }

    fn advance(&mut self, previous: &url::Url, crosses: bool) {
        let Some(origin) = &self.origin else { return };
        if crosses {
            if !self.redirect_tainted && !origin.same_origin_with_url(previous) {
                self.redirect_tainted = true;
                self.origin = Some(SecurityOrigin::opaque());
            }
            self.cors = true;
        }
    }

    /// Fetch §3.2, append a request Origin header after any method rewrite.
    fn attach(&self, request: &mut Request) {
        if let Some(origin) = &self.origin {
            request
                .headers
                .retain(|(k, _)| !k.eq_ignore_ascii_case("origin"));
            if self.cors || !matches!(request.method.as_str(), "GET" | "HEAD") {
                request.headers.push(("Origin".into(), origin.serialize()));
            }
        }
    }

    pub(crate) fn finish(
        &self,
        response: &Response,
    ) -> Result<Option<crate::CheckedCors>, NetError> {
        self.check(response)?;
        Ok(self.origin.as_ref().map(|_| crate::CheckedCors {
            cross_origin: self.cors,
        }))
    }

    fn check(&self, response: &Response) -> Result<(), NetError> {
        if let Some(origin) = self.origin.as_ref().filter(|_| self.cors) {
            crate::cors::cors_check(
                &origin.serialize(),
                &response.headers,
                self.credentials == CredentialsMode::Include,
            )?;
        }
        Ok(())
    }
}

async fn send_hop(
    transport: &HttpTransport,
    request: &Request,
    original: CredentialsMode,
    tainted: bool,
    allow_credentials: bool,
    cancel: Option<&crate::CancelHandle>,
    image: Option<&mut crate::pool::WaitBudget>,
) -> Result<Response, NetError> {
    // Fetch §4.6 steps 8.3–4. Select the connection for this hop.
    let include = allow_credentials
        && crate::include_credentials(original, request.origin.as_ref(), &request.url, tainted);
    transport.send_timed(request, cancel, include, image).await
}

/// Follow redirects for a request, returning the final response.
///
/// - Fetch §4.5 step 12: rewrite POST on 301/302 and methods other than
///   GET and HEAD on 303 to GET without a body.
/// - 307, 308: preserve method and body
/// - Each redirect URL is validated against SSRF rules (unless
///   `allow_private_ips` is true, for testing)
///
/// Honours [`Request::redirect`]:
/// - [`RedirectMode::Follow`] (default): auto-follow as above.
/// - [`RedirectMode::Error`]: return [`NetErrorKind::BadRedirect`]
///   on the first 3xx (no further hops).
/// - [`RedirectMode::Manual`]: return the 3xx response as-is so
///   callers can construct an `OpaqueRedirect`-typed Response
///   (WHATWG Fetch §4.4).
///
/// Fetch §4.5 resumes fetching at the new URL. The preflight cache
/// is required for redirected requests that need Fetch §4.8.
///
/// The second tuple element is the wire mode for cookie storage.
/// Elidex limits Include to SameOrigin after a cross-origin CORS hop.
///
/// On success the returned [`Response`] carries:
/// - `url_list` = full redirect chain (one entry per hop, original
///   request URL first, [`Response::url`] last). See [`Response::url_list`].
/// - `is_redirect_tainted` = `true` once **any** hop crossed origin
///   so that a return to the initiator retains CORS response tainting.
pub async fn follow_redirects(
    transport: &HttpTransport,
    request: Request,
    max_redirects: u32,
    preflight_cache: Option<&PreflightCache>,
    cancel: Option<&crate::CancelHandle>,
    allow_credentials: bool,
) -> Result<(Response, CredentialsMode), NetError> {
    let (response, credentials, cors) = follow_timed(
        transport,
        request,
        max_redirects,
        preflight_cache,
        cancel,
        allow_credentials,
        None,
    )
    .await?;
    cors.check(&response)?;
    Ok((response, credentials))
}

pub(crate) async fn follow_timed(
    transport: &HttpTransport,
    mut request: Request,
    max_redirects: u32,
    preflight_cache: Option<&PreflightCache>,
    cancel: Option<&crate::CancelHandle>,
    allow_credentials: bool,
    mut image: Option<&mut crate::pool::WaitBudget>,
) -> Result<(Response, CredentialsMode, CorsState), NetError> {
    let skip_ssrf = transport.config().allow_private_ips;
    let mut redirects = 0u32;
    let redirect_mode = request.redirect;
    // Fetch §2.2.5 starts the request URL list with the original URL.
    // HTTP-redirect fetch (§4.5 step 18) appends each followed location.
    let mut url_list: Vec<url::Url> = vec![request.url.clone()];
    // Fetch §§4.6 and 4.10 use the original mode throughout.
    // Narrowing credentials for cookies does not change the connection key.
    let mut state = CorsState::new(&request)?;
    let mut tainted = false;

    let mut response = loop {
        state.attach(&mut request);
        preflight_hop(
            transport,
            &request,
            &state,
            preflight_cache,
            cancel,
            image.as_deref_mut(),
        )
        .await?;
        let response = send_hop(
            transport,
            &request,
            state.credentials,
            tainted,
            allow_credentials,
            cancel,
            image.as_deref_mut(),
        )
        .await?;

        if !is_redirect(response.status) {
            break response;
        }
        // Fetch §4.4, check intermediate responses before following.
        state.check(&response)?;
        match redirect_mode {
            RedirectMode::Follow => {}
            RedirectMode::Manual => break response,
            RedirectMode::Error => {
                return Err(NetError::new(
                    NetErrorKind::BadRedirect,
                    format!(
                        "{} redirect blocked by request.redirect=error",
                        response.status
                    ),
                ));
            }
        }
        // Fetch §4.5 steps 3–8. Resolve and check the scheme before the limit.
        let Some(mut next_url) = resolve_next_url(&request, &response, skip_ssrf)? else {
            break response;
        };
        if redirects >= max_redirects {
            return Err(NetError::new(
                NetErrorKind::TooManyRedirects,
                format!("exceeded {max_redirects} redirects"),
            ));
        }

        redirects += 1;

        let cors = request
            .origin
            .as_ref()
            .filter(|_| state.origin.is_some())
            .map(|source| (source, state.cors));
        let crosses = check_next_hop(&request, cors, &mut next_url)?;
        let (method, body, headers) = prepare_next_hop_request(&request, &response, &next_url);
        let wire_credentials = match (request.mode, crosses, request.credentials) {
            (RequestMode::Cors, true, CredentialsMode::Include) => CredentialsMode::SameOrigin,
            _ => request.credentials,
        };
        state.advance(&request.url, crosses);
        tainted |= crosses;
        url_list.push(next_url.clone());
        request = Request {
            method,
            headers,
            url: next_url,
            body,
            credentials: wire_credentials,
            ..request
        };
    };
    response.url_list = url_list;
    response.is_redirect_tainted = tainted;
    Ok((response, request.credentials, state))
}

async fn preflight_hop(
    transport: &HttpTransport,
    request: &Request,
    state: &CorsState,
    cache: Option<&PreflightCache>,
    cancel: Option<&crate::CancelHandle>,
    image: Option<&mut crate::pool::WaitBudget>,
) -> Result<(), NetError> {
    if !state.cors {
        return Ok(());
    }
    // The current cache key cannot represent redirect-taint (Fetch §4.9).
    let cache = cache.filter(|_| !state.redirect_tainted);
    let probe;
    let actual = if state.redirect_tainted || state.credentials != request.credentials {
        probe = Request {
            origin: state.origin.clone(),
            credentials: state.credentials,
            ..request.clone()
        };
        &probe
    } else {
        request
    };
    run_preflight_with_wire_mode(transport, cache, actual, request.credentials, cancel, image).await
}

fn check_next_hop(
    request: &Request,
    cors: Option<(&elidex_plugin::SecurityOrigin, bool)>,
    next_url: &mut url::Url,
) -> Result<bool, NetError> {
    if let Some((origin, cors_tainted)) = cors {
        check_cors_location(origin, cors_tainted, next_url)?;
    }
    // Fetch §4.5 steps 9–10 inspect the original Location before sanitizing.
    crate::strip_url_credentials(next_url);
    let crosses = !is_same_origin(&request.url, next_url);
    // Fetch §4.5 returns to main fetch (§4.1, same-origin mode).
    if crosses && request.mode == RequestMode::SameOrigin {
        return Err(NetError::new(
            NetErrorKind::CorsBlocked,
            "same-origin request changed origin",
        ));
    }
    Ok(crosses)
}

/// Fetch §4.5 steps 9–10 and URL Standard #include-credentials.
fn check_cors_location(
    origin: &elidex_plugin::SecurityOrigin,
    cors_tainted: bool,
    location: &url::Url,
) -> Result<(), NetError> {
    let includes_credentials =
        !location.username().is_empty() || location.password().is_some_and(|p| !p.is_empty());
    if includes_credentials && (!origin.same_origin_with_url(location) || cors_tainted) {
        return Err(NetError::new(
            NetErrorKind::CorsBlocked,
            "CORS redirect blocked",
        ));
    }
    Ok(())
}

/// Fetch §2.2.6 location URL and §4.5 steps 3–6.
fn resolve_next_url(
    request: &Request,
    response: &Response,
    skip_ssrf: bool,
) -> Result<Option<url::Url>, NetError> {
    let mut locations = response
        .headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("location"));
    let Some((_, location)) = locations.next() else {
        return Ok(None);
    };
    // Fetch §2.2.2, extract header list values, step 2.
    if locations.next().is_some() {
        return Err(NetError::new(
            NetErrorKind::InvalidUrl,
            "multiple Location fields",
        ));
    }
    let mut next_url = response.url.join(location).map_err(|e| {
        NetError::with_source(
            NetErrorKind::InvalidUrl,
            // Without the value: it does not parse, so a username and password in it
            // could not be removed.
            "invalid redirect URL",
            e,
        )
    })?;
    // The fragment is not sent on the wire (hyper's `PathAndQuery` drops it).
    if next_url.fragment().is_none() {
        next_url.set_fragment(request.url.fragment());
    }
    // SSRF re-validation on the redirect target (defense-in-depth).
    // This is a URL-level check only — the real DNS-level guard is
    // in `Connector::resolve_and_validate()`, which validates
    // resolved IPs.
    // Allowing private IPs does not waive the HTTP(S) scheme check.
    if !skip_ssrf || !matches!(next_url.scheme(), "http" | "https") {
        elidex_plugin::url_security::validate_url(&next_url)?;
    }
    Ok(Some(next_url))
}

/// Fetch §4.5 step 12. A 303 preserves GET and HEAD. A 301 or 302
/// only rewrites POST. A 307 or 308 preserves the method and body.
///
/// Cross-origin redirects strip credential headers
/// ([`filter_headers_for_redirect`]), and method-changing
/// redirects additionally drop request-body headers.
fn prepare_next_hop_request(
    request: &Request,
    response: &Response,
    next_url: &url::Url,
) -> (String, Bytes, Vec<(String, String)>) {
    let changes_method = (matches!(response.status, 301 | 302) && request.method == "POST")
        || (response.status == 303 && !matches!(request.method.as_str(), "GET" | "HEAD"));
    let (method, body) = if changes_method {
        ("GET".to_string(), Bytes::new())
    } else {
        (request.method.clone(), request.body.clone())
    };
    let mut headers = filter_headers_for_redirect(&request.headers, &request.url, next_url);
    if changes_method {
        headers.retain(|(k, _)| {
            let lower = k.to_ascii_lowercase();
            lower != "content-type"
                && lower != "content-length"
                && lower != "content-encoding"
                && lower != "content-language"
                && lower != "content-location"
                && lower != "transfer-encoding"
        });
    }
    (method, body, headers)
}

/// Check if a status code is a redirect.
pub(crate) fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

/// Filter headers for redirect — strip sensitive headers on cross-origin.
///
/// Per RFC 9110 §15.4, `Authorization`, `Cookie`, `Proxy-Authorization`,
/// and `Referer` headers are stripped when the redirect target differs in
/// origin (scheme, host, or port) from the original request.
fn filter_headers_for_redirect(
    headers: &[(String, String)],
    original_url: &url::Url,
    redirect_url: &url::Url,
) -> Vec<(String, String)> {
    if is_same_origin(original_url, redirect_url) {
        return headers.to_vec();
    }
    // Cross-origin: strip credentials
    headers
        .iter()
        .filter(|(k, _)| {
            let lower = k.to_ascii_lowercase();
            lower != "authorization"
                && lower != "cookie"
                && lower != "proxy-authorization"
                && lower != "referer"
        })
        .cloned()
        .collect()
}

/// Check if two URLs share the same origin (scheme + host + port).
fn is_same_origin(a: &url::Url, b: &url::Url) -> bool {
    a.scheme() == b.scheme()
        && a.host_str() == b.host_str()
        && a.port_or_known_default() == b.port_or_known_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_redirect_status() {
        assert!(is_redirect(301));
        assert!(is_redirect(302));
        assert!(is_redirect(303));
        assert!(is_redirect(307));
        assert!(is_redirect(308));
        assert!(!is_redirect(200));
        assert!(!is_redirect(404));
        assert!(!is_redirect(500));
    }

    #[tokio::test]
    async fn head_301_preserves_method() {
        use crate::transport::TransportConfig;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let port = addr.port();

        tokio::spawn(async move {
            // First request: 301 redirect
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let n = stream.read(&mut buf).await.unwrap();
            let req = String::from_utf8_lossy(&buf[..n]);
            assert!(req.starts_with("HEAD"), "expected HEAD request, got: {req}");
            let response = format!(
                "HTTP/1.1 301 Moved\r\nLocation: http://127.0.0.1:{port}/dest\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(response.as_bytes()).await.unwrap();
            drop(stream);

            // Second request: should still be HEAD (not GET)
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let n = stream.read(&mut buf).await.unwrap();
            let req = String::from_utf8_lossy(&buf[..n]);
            assert!(
                req.starts_with("HEAD"),
                "expected HEAD preserved, got: {req}"
            );
            let response = b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            stream.write_all(response).await.unwrap();
        });

        let transport = HttpTransport::with_config(TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        });

        let request = Request {
            method: "HEAD".to_string(),
            url: url::Url::parse(&format!("http://127.0.0.1:{port}/src")).unwrap(),
            headers: Vec::new(),
            body: Bytes::new(),
            ..Default::default()
        };

        let (response, _) = follow_redirects(&transport, request, 20, None, None, true)
            .await
            .unwrap();
        assert_eq!(response.status, 200);
    }

    #[tokio::test]
    async fn redirect_to_private_ip_blocked() {
        use crate::transport::TransportConfig;
        use tokio::io::AsyncWriteExt;
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        // Spawn server that redirects to a private IP
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let _ = tokio::io::AsyncReadExt::read(&mut stream, &mut buf).await;
            let response = "HTTP/1.1 301 Moved\r\nLocation: http://10.0.0.1/secret\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string();
            stream.write_all(response.as_bytes()).await.unwrap();
        });

        // Note: allow_private_ips is true, so the URL-level SSRF check
        // in follow_redirects is skipped. The DNS-level SSRF guard in
        // Connector::resolve_and_validate() is also skipped. The error
        // here comes from TCP connection failure to 10.0.0.1, not from
        // SSRF blocking. The actual SSRF protection on redirect targets
        // is tested below in redirect_ssrf_validation_unit_test.
        let transport = HttpTransport::with_config(TransportConfig {
            allow_private_ips: true,
            connect_timeout: std::time::Duration::from_secs(1),
            request_timeout: std::time::Duration::from_secs(2),
            ..Default::default()
        });

        let request = Request {
            method: "GET".to_string(),
            url: url::Url::parse(&format!("http://127.0.0.1:{}/", addr.port())).unwrap(),
            headers: Vec::new(),
            body: Bytes::new(),
            ..Default::default()
        };

        let result = follow_redirects(&transport, request, 20, None, None, true).await;
        assert!(result.is_err());
    }

    /// Verify that `validate_url` correctly blocks private-IP redirect
    /// targets at the URL level (independently of `follow_redirects`).
    #[test]
    fn redirect_ssrf_validation_unit_test() {
        use crate::error::NetErrorKind;

        // Private IPv4
        let url = url::Url::parse("http://10.0.0.1/secret").unwrap();
        let err = elidex_plugin::url_security::validate_url(&url).unwrap_err();
        assert_eq!(Into::<NetError>::into(err).kind, NetErrorKind::SsrfBlocked);

        // Loopback
        let url = url::Url::parse("http://127.0.0.1/secret").unwrap();
        assert!(elidex_plugin::url_security::validate_url(&url).is_err());

        // Public IP should pass
        let url = url::Url::parse("http://93.184.216.34/").unwrap();
        assert!(elidex_plugin::url_security::validate_url(&url).is_ok());
    }

    #[tokio::test]
    async fn follow_redirect_301() {
        use crate::transport::TransportConfig;
        use tokio::io::AsyncWriteExt;
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let port = addr.port();

        // Spawn server: first request → 301, second request → 200
        tokio::spawn(async move {
            // First request: redirect
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let _ = tokio::io::AsyncReadExt::read(&mut stream, &mut buf).await;
            let response = format!(
                "HTTP/1.1 301 Moved\r\nLocation: http://127.0.0.1:{port}/dest\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(response.as_bytes()).await.unwrap();
            drop(stream);

            // Second request: final response
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let _ = tokio::io::AsyncReadExt::read(&mut stream, &mut buf).await;
            let response = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
            stream.write_all(response).await.unwrap();
        });

        let transport = HttpTransport::with_config(TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        });

        let request = Request {
            method: "GET".to_string(),
            url: url::Url::parse(&format!("http://127.0.0.1:{port}/src")).unwrap(),
            headers: Vec::new(),
            body: Bytes::new(),
            ..Default::default()
        };

        let (response, _) = follow_redirects(&transport, request, 20, None, None, true)
            .await
            .unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.body.as_ref(), b"ok");
    }

    #[test]
    fn filter_headers_same_origin_keeps_all() {
        let headers = vec![
            ("authorization".to_string(), "Bearer token".to_string()),
            ("accept".to_string(), "text/html".to_string()),
        ];
        let from = url::Url::parse("https://example.com/a").unwrap();
        let to = url::Url::parse("https://example.com/b").unwrap();
        let filtered = filter_headers_for_redirect(&headers, &from, &to);
        assert_eq!(filtered.len(), 2);
    }

    #[test]
    fn filter_headers_cross_origin_strips_credentials() {
        let headers = vec![
            ("authorization".to_string(), "Bearer token".to_string()),
            ("cookie".to_string(), "sid=abc".to_string()),
            ("proxy-authorization".to_string(), "Basic xyz".to_string()),
            ("accept".to_string(), "text/html".to_string()),
        ];
        let from = url::Url::parse("https://example.com/a").unwrap();
        let to = url::Url::parse("https://attacker.com/b").unwrap();
        let filtered = filter_headers_for_redirect(&headers, &from, &to);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].0, "accept");
    }

    #[test]
    fn filter_headers_cross_origin_strips_referer() {
        let headers = vec![
            (
                "referer".to_string(),
                "https://example.com/page".to_string(),
            ),
            ("accept".to_string(), "text/html".to_string()),
        ];
        let from = url::Url::parse("https://example.com/a").unwrap();
        let to = url::Url::parse("https://other.com/b").unwrap();
        let filtered = filter_headers_for_redirect(&headers, &from, &to);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].0, "accept");
    }

    #[test]
    #[allow(clippy::many_single_char_names)] // Short URL variable names (a, b, c, ...) are clear in test context.
    fn is_same_origin_checks_scheme_host_port() {
        let a = url::Url::parse("https://example.com/a").unwrap();
        let b = url::Url::parse("https://example.com/b").unwrap();
        assert!(is_same_origin(&a, &b));

        let c = url::Url::parse("http://example.com/a").unwrap();
        assert!(!is_same_origin(&a, &c)); // different scheme

        let d = url::Url::parse("https://other.com/a").unwrap();
        assert!(!is_same_origin(&a, &d)); // different host

        let e = url::Url::parse("https://example.com:8443/a").unwrap();
        assert!(!is_same_origin(&a, &e)); // different port
    }

    /// Spawn a TCP listener that always answers with the supplied
    /// raw bytes on the first accepted connection.  Returns the
    /// bound port.  Used by the redirect-mode tests below.
    async fn spawn_one_shot(response_bytes: &[u8]) -> u16 {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;
        let response_bytes = response_bytes.to_vec();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf).await;
            stream.write_all(&response_bytes).await.unwrap();
        });
        port
    }

    #[tokio::test]
    async fn fetch_redirect_steps_location() {
        let transport = HttpTransport::with_config(crate::transport::TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        });
        for (fields, expected) in [
            ("Location: \r\n", NetErrorKind::TooManyRedirects),
            ("Location: https://[\r\n", NetErrorKind::InvalidUrl),
            ("Location: /a\r\nlOcAtIoN: /a\r\n", NetErrorKind::InvalidUrl),
        ] {
            let reply = format!("HTTP/1.1 302 Found\r\n{fields}Content-Length: 0\r\n\r\n");
            let port = spawn_one_shot(reply.as_bytes()).await;
            let request = get_request(&format!("http://127.0.0.1:{port}/"));
            let error = follow_redirects(&transport, request, 0, None, None, true)
                .await
                .unwrap_err();
            assert_eq!(error.kind, expected, "{fields}");
        }
    }

    #[tokio::test]
    async fn fetch_redirect_steps_null() {
        let transport = HttpTransport::with_config(crate::transport::TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        });
        for mode in [
            RedirectMode::Error,
            RedirectMode::Manual,
            RedirectMode::Follow,
        ] {
            let port = spawn_one_shot(b"HTTP/1.1 302 Found\r\nContent-Length: 2\r\n\r\nok").await;
            let mut request = get_request(&format!("http://127.0.0.1:{port}/"));
            request.redirect = mode;
            let url = request.url.clone();
            let result = follow_redirects(&transport, request, 0, None, None, true).await;
            if mode == RedirectMode::Error {
                assert_eq!(result.unwrap_err().kind, NetErrorKind::BadRedirect);
            } else {
                let (res, _) = result.unwrap();
                assert_eq!(res.status, 302);
                assert_eq!(res.body.as_ref(), b"ok");
                assert_eq!(res.url_list, [url]);
                assert!(!res.is_redirect_tainted);
            }
        }
    }

    #[tokio::test]
    async fn fetch_redirect_step_order() {
        let transport = HttpTransport::with_config(crate::transport::TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        });
        for (response, expected) in [
            (b"HTTP/1.1 302 Found\r\nLocation: ftp://example.test/\r\nContent-Length: 0\r\n\r\n".as_slice(), NetErrorKind::SsrfBlocked),
            (b"HTTP/1.1 302 Found\r\nLocation: https://user@example.test/\r\nContent-Length: 0\r\n\r\n".as_slice(), NetErrorKind::TooManyRedirects),
        ] {
            let port = spawn_one_shot(response).await;
            let mut request = get_request(&format!("http://127.0.0.1:{port}/"));
            request.mode = RequestMode::Cors;
            request.origin = Some(elidex_plugin::SecurityOrigin::from_url(&request.url));
            let error = follow_redirects(&transport, request, 0, None, None, true).await.unwrap_err();
            assert_eq!(error.kind, expected);
        }
    }

    #[tokio::test]
    async fn redirect_mode_error_rejects_3xx() {
        use crate::transport::TransportConfig;
        let port = spawn_one_shot(
            b"HTTP/1.1 302 Found\r\nLocation: /next\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        )
        .await;
        let transport = HttpTransport::with_config(TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        });
        let request = Request {
            method: "GET".to_string(),
            url: url::Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap(),
            headers: Vec::new(),
            body: Bytes::new(),
            redirect: RedirectMode::Error,
            ..Default::default()
        };
        let err = follow_redirects(&transport, request, 20, None, None, true)
            .await
            .unwrap_err();
        assert_eq!(err.kind, NetErrorKind::BadRedirect);
    }

    #[tokio::test]
    async fn redirect_mode_manual_returns_3xx_unfollowed() {
        use crate::transport::TransportConfig;
        let port = spawn_one_shot(
            b"HTTP/1.1 302 Found\r\nLocation: /next\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        )
        .await;
        let transport = HttpTransport::with_config(TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        });
        let request = Request {
            method: "GET".to_string(),
            url: url::Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap(),
            headers: Vec::new(),
            body: Bytes::new(),
            redirect: RedirectMode::Manual,
            ..Default::default()
        };
        let (response, _) = follow_redirects(&transport, request, 20, None, None, true)
            .await
            .unwrap();
        assert_eq!(response.status, 302);
    }

    fn redirect_response(location: &str) -> Response {
        let u = url::Url::parse("http://example.com/old").unwrap();
        Response {
            status: 302,
            headers: vec![("Location".to_string(), location.to_string())],
            body: Bytes::new(),
            url: u.clone(),
            version: crate::HttpVersion::H1,
            url_list: vec![u],
            encoded_size: None,
            status_message: std::borrow::Cow::Borrowed(&[]),
            is_redirect_tainted: false,
            checked_cors: None,
        }
    }

    fn get_request(url: &str) -> Request {
        Request {
            method: "GET".to_string(),
            url: url::Url::parse(url).unwrap(),
            headers: Vec::new(),
            body: Bytes::new(),
            ..Default::default()
        }
    }

    #[test]
    fn resolve_next_url_fragment_cases() {
        // (request URL, Location, resolved URL). Fetch §2.2.6 "location URL" step 4:
        // a Location without a fragment inherits the request's; an empty fragment is
        // still a fragment (non-null) and is not overridden.
        let cases = [
            (
                "http://example.com/old#s",
                "/new",
                "http://example.com/new#s",
            ),
            (
                "http://example.com/old#s",
                "/new#t",
                "http://example.com/new#t",
            ),
            (
                "http://example.com/old#s",
                "/new#",
                "http://example.com/new#",
            ),
            ("http://example.com/old#", "/new", "http://example.com/new#"),
            (
                "http://example.com/old",
                "/new?q=1",
                "http://example.com/new?q=1",
            ),
        ];
        for (source, location, expected) in cases {
            let request = get_request(source);
            let mut response = redirect_response(location);
            response.url = request.url.clone();
            let next = resolve_next_url(&request, &response, true)
                .unwrap()
                .unwrap();
            assert_eq!(next.as_str(), expected, "{source} -> {location}");
        }
    }

    fn redirect_bytes(location: &str) -> Vec<u8> {
        format!("HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .into_bytes()
    }

    const OK_BYTES: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";

    /// Follow `start_path` (fragment included) through the scripted `redirects`
    /// (`Location` values) and a final 200. Returns the response and the request
    /// line of each request the server saw.
    async fn follow_scripted(start_path: &str, redirects: &[&str]) -> (Response, Vec<String>) {
        use crate::transport::TransportConfig;
        let mut responses: Vec<Vec<u8>> = redirects.iter().map(|l| redirect_bytes(l)).collect();
        responses.push(OK_BYTES.to_vec());
        let (port, recorded) =
            crate::preflight_integration_tests::spawn_scripted_server(responses).await;
        let transport = HttpTransport::with_config(TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        });
        let request = get_request(&format!("http://127.0.0.1:{port}{start_path}"));
        let (response, _) = follow_redirects(&transport, request, 20, None, None, true)
            .await
            .unwrap();
        let lines = recorded
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.lines().next().unwrap_or_default().to_string())
            .collect();
        (response, lines)
    }

    #[tokio::test]
    async fn redirect_inherits_fragment_in_final_url_but_not_on_the_wire() {
        let (response, lines) = follow_scripted("/old#s", &["/new"]).await;
        assert_eq!(response.status_message.as_ref(), b"OK");
        assert_eq!(response.status, 200);
        let port = response.url.port().unwrap();
        assert_eq!(
            response.url.as_str(),
            format!("http://127.0.0.1:{port}/new#s")
        );
        assert_eq!(
            response.url_list.last().map(url::Url::as_str),
            Some(format!("http://127.0.0.1:{port}/new#s").as_str())
        );
        // The fragment is a client-side concept: never in the request target.
        assert_eq!(lines, ["GET /old HTTP/1.1", "GET /new HTTP/1.1"]);
    }

    #[tokio::test]
    async fn redirect_location_fragment_replaces_the_request_fragment() {
        let (response, lines) = follow_scripted("/old#s", &["/new#t"]).await;
        let port = response.url.port().unwrap();
        assert_eq!(
            response.url.as_str(),
            format!("http://127.0.0.1:{port}/new#t")
        );
        assert_eq!(lines.last().map(String::as_str), Some("GET /new HTTP/1.1"));
    }

    #[tokio::test]
    async fn multi_hop_redirect_carries_the_fragment_and_resolves_relative_locations() {
        // `/a#s` -> `/dir/b#t` -> `c` (relative to `/dir/b`) ends at `/dir/c#t`.
        let (response, lines) = follow_scripted("/a#s", &["/dir/b#t", "c"]).await;
        let port = response.url.port().unwrap();
        assert_eq!(
            response.url.as_str(),
            format!("http://127.0.0.1:{port}/dir/c#t")
        );
        assert_eq!(
            lines,
            [
                "GET /a HTTP/1.1",
                "GET /dir/b HTTP/1.1",
                "GET /dir/c HTTP/1.1"
            ]
        );

        // An explicit empty fragment is a fragment: `/dir/b#` -> `c` ends at `/dir/c#`.
        let (response, _) = follow_scripted("/dir/b#", &["c"]).await;
        let port = response.url.port().unwrap();
        assert_eq!(
            response.url.as_str(),
            format!("http://127.0.0.1:{port}/dir/c#")
        );
    }
}
