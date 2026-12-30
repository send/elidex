//! SSE connection layer — raw TCP/TLS, HTTP request building, response
//! validation, redirect following, and CORS checking.

use std::sync::Arc;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};

/// Combined async read+write trait for SSE stream abstraction (TLS or plain TCP).
pub(super) trait AsyncReadWrite: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> AsyncReadWrite for T {}

/// Error classification for SSE connection attempts.
pub(super) enum SseConnectError {
    /// Fatal: HTTP non-200 or wrong Content-Type. Don't reconnect.
    Fatal(String),
    /// Recoverable: network error. Auto-reconnect after retry delay.
    Recoverable(String),
}

/// Result of reading an SSE HTTP response status and headers.
enum SseResponseResult {
    /// 200 OK with valid `text/event-stream` content type.
    Ok,
    /// Redirect (301, 302, 303, 307, 308) with a `Location` URL.
    Redirect(String),
}

/// Result of a single SSE connection attempt (before redirect resolution).
pub(super) enum SseConnectResult {
    /// Successfully connected with valid 200 + text/event-stream response.
    Connected(BufReader<Box<dyn AsyncReadWrite>>),
    /// Server responded with a redirect; follow the Location.
    Redirect(String),
}

#[derive(Clone, Copy, Default)]
struct StreamCors<'a> {
    origin: Option<&'a str>,
    with_credentials: bool,
    tainted: bool,
}

/// Maximum number of HTTP redirects to follow (matches elidex-net redirect.rs).
const MAX_SSE_REDIRECTS: u32 = 20;

/// Connect to an SSE endpoint and return a buffered reader over the body stream.
///
/// Establishes a raw TCP (or TLS for HTTPS) connection, sends an HTTP/1.1 GET
/// request, validates the response status and `Content-Type`, follows redirects
/// (up to 20 hops), and returns a `BufReader` positioned at the start of the
/// response body for incremental line-by-line reading.
///
/// If `origin` is `Some`, an `Origin` header is sent and CORS validation is
/// performed on cors-tainted redirects and on the final response.
///
/// Returns `(reader, final_url)` where `final_url` is the URL that produced the
/// 200 OK + `text/event-stream` response (i.e. the URL after all HTTP 3xx
/// redirects have been resolved).  Callers use this for WHATWG HTML §9.2
/// `MessageEvent.origin` serialization.
pub(super) async fn connect_sse_stream(
    url: &url::Url,
    last_event_id: &str,
    mut jar: Option<&crate::CookieJar>,
    origin: Option<&str>,
    with_credentials: bool,
    connection: Option<&crate::broker::realtime::Completion>,
) -> Result<(BufReader<Box<dyn AsyncReadWrite>>, url::Url), SseConnectError> {
    let mut current_url = url.clone();
    let mut cors = StreamCors {
        origin,
        with_credentials,
        tainted: false,
    };

    for _ in 0..MAX_SSE_REDIRECTS {
        // Keep cookie selection within the initial origin for this connection.
        // Once the chain leaves it, even a return hop has no jar.
        if current_url.origin() != url.origin() {
            jar = None;
        }
        // Fetch §4.1 retains cors response tainting across redirects.
        cors.tainted |= origin.is_some_and(|o| o != current_url.origin().ascii_serialization());
        if connection.is_some_and(|end| !end.permits()) {
            return Err(SseConnectError::Fatal("closed".into()));
        }
        let reader = connect_sse_single(&current_url, last_event_id, jar, cors).await?;
        match reader {
            SseConnectResult::Connected(reader) => return Ok((reader, current_url.clone())),
            SseConnectResult::Redirect(location) => {
                // Resolve relative Location against the current URL.
                current_url = current_url.join(&location).map_err(|e| {
                    SseConnectError::Fatal(format!(
                        "SSE: invalid redirect Location '{location}': {e}"
                    ))
                })?;
                // Re-validate: redirect target must be http/https (not ws/ftp/etc.)
                // and must pass SSRF checks.
                match current_url.scheme() {
                    "http" | "https" => {}
                    s => {
                        return Err(SseConnectError::Fatal(format!(
                            "SSE: redirect to unsupported scheme '{s}'"
                        )));
                    }
                }
                if let Err(e) = elidex_plugin::url_security::validate_url(&current_url) {
                    return Err(SseConnectError::Fatal(format!(
                        "SSE: redirect target blocked: {e}"
                    )));
                }
            }
        }
    }

    Err(SseConnectError::Fatal(
        "SSE: too many redirects (> 20)".to_string(),
    ))
}

/// Perform a single SSE connection attempt (no redirect following).
async fn connect_sse_single(
    url: &url::Url,
    last_event_id: &str,
    jar: Option<&crate::CookieJar>,
    cors: StreamCors<'_>,
) -> Result<SseConnectResult, SseConnectError> {
    let host = url
        .host_str()
        .ok_or_else(|| SseConnectError::Recoverable("SSE: URL has no host".to_string()))?;
    let stream = open_stream(url, host).await?;
    let mut headers = Vec::new();
    if !last_event_id.is_empty() {
        headers.push(("Last-Event-ID".to_owned(), last_event_id.to_owned()));
    }
    if let Some(value) = jar.and_then(|jar| jar.cookie_header_for_url(url)) {
        headers.push(("Cookie".to_owned(), value));
    }
    let req_buf = build_sse_request(url, host, &headers, cors.origin);
    // Send HTTP request and validate response (shared for TLS and plain TCP).
    send_and_validate_sse(stream, &req_buf, cors).await
}

async fn open_stream(
    url: &url::Url,
    host: &str,
) -> Result<Box<dyn AsyncReadWrite>, SseConnectError> {
    #[cfg(test)]
    if let Some(io) = super::test_io::take(url) {
        return Ok(Box::new(io));
    }
    let scheme = url.scheme();
    let default_port: u16 = if scheme == "https" { 443 } else { 80 };
    let port = url.port().unwrap_or(default_port);

    let tcp = crate::connector::TcpDial::STREAM
        .connect(host, port)
        .await
        .map_err(|e| {
            if e.kind == crate::error::NetErrorKind::SsrfBlocked {
                SseConnectError::Fatal(format!("SSE: {e}"))
            } else {
                SseConnectError::Recoverable(format!(
                    "SSE: TCP connect to {host}:{port} failed: {e}"
                ))
            }
        })?;

    // Build the stream: TLS for https, plain TCP otherwise.
    let stream: Box<dyn AsyncReadWrite> = if scheme == "https" {
        let tls_config = crate::tls::build_tls_config();
        let mut sse_tls_config = (*tls_config).clone();
        sse_tls_config.alpn_protocols = vec![b"http/1.1".to_vec()];
        let connector = tokio_rustls::TlsConnector::from(Arc::new(sse_tls_config));
        let server_name = crate::tls::server_name(host).map_err(|e| {
            SseConnectError::Recoverable(format!("SSE: invalid server name {host}: {e}"))
        })?;
        let tls_stream = connector.connect(server_name, tcp).await.map_err(|e| {
            SseConnectError::Recoverable(format!("SSE: TLS handshake with {host} failed: {e}"))
        })?;
        Box::new(tls_stream)
    } else {
        Box::new(tcp)
    };

    Ok(stream)
}

/// Send the HTTP request on a connected stream, validate the response, and
/// return either a connected body reader or a redirect location.
async fn send_and_validate_sse(
    mut stream: Box<dyn AsyncReadWrite>,
    req_buf: &str,
    cors: StreamCors<'_>,
) -> Result<SseConnectResult, SseConnectError> {
    stream.write_all(req_buf.as_bytes()).await.map_err(|e| {
        SseConnectError::Recoverable(format!("SSE: failed to send HTTP request: {e}"))
    })?;
    stream
        .flush()
        .await
        .map_err(|e| SseConnectError::Recoverable(format!("SSE: flush failed: {e}")))?;

    // Use a single BufReader with the target capacity for both header validation
    // and body streaming. Avoids double-buffering (BufReader<BufReader<Stream>>)
    // which would cause data loss from the inner buffer being invisible to the outer.
    let mut reader = BufReader::with_capacity(65536, stream);
    match validate_sse_response(&mut reader, cors).await? {
        SseResponseResult::Ok => Ok(SseConnectResult::Connected(reader)),
        SseResponseResult::Redirect(loc) => Ok(SseConnectResult::Redirect(loc)),
    }
}

/// Build the raw HTTP/1.1 GET request string for an SSE connection.
///
/// If `origin` is `Some`, an `Origin` header is included for CORS.
fn build_sse_request(
    url: &url::Url,
    host: &str,
    headers: &[(String, String)],
    origin: Option<&str>,
) -> String {
    // Build path + query without fragment (fragments must not be sent in HTTP requests).
    let mut path_and_query = url.path().to_owned();
    if let Some(query) = url.query() {
        path_and_query.push('?');
        path_and_query.push_str(query);
    }
    // Build Host header: bracket IPv6 addresses, include port for non-default ports.
    let default_port: u16 = if url.scheme() == "https" { 443 } else { 80 };
    let host_header = if host.contains(':') {
        // IPv6 address — wrap in brackets per RFC 2732.
        match url.port() {
            Some(p) if p != default_port => format!("[{host}]:{p}"),
            _ => format!("[{host}]"),
        }
    } else {
        match url.port() {
            Some(p) if p != default_port => format!("{host}:{p}"),
            _ => host.to_string(),
        }
    };
    let mut req_buf = format!(
        "GET {path_and_query} HTTP/1.1\r\nHost: {host_header}\r\nAccept: text/event-stream\r\nAccept-Encoding: identity\r\nCache-Control: no-cache\r\n"
    );
    if let Some(orig) = origin {
        use std::fmt::Write;
        let _ = write!(req_buf, "Origin: {orig}\r\n");
    }
    for (name, value) in headers {
        use std::fmt::Write;
        if name.eq_ignore_ascii_case("accept-encoding") {
            continue;
        }
        // Prevent header injection by stripping CR/LF from header values.
        let sanitized = value.replace(['\r', '\n'], "");
        let _ = write!(req_buf, "{name}: {sanitized}\r\n");
    }
    req_buf.push_str("\r\n");
    req_buf
}

/// Local byte budget for the status line, fields and terminating empty line.
const MAX_SSE_HEAD_BYTES: u64 = 64 * 1024;

async fn read_sse_fields<R: tokio::io::AsyncBufRead + Unpin>(
    reader: &mut tokio::io::Take<R>,
) -> Result<String, SseConnectError> {
    let mut fields = String::new();
    let mut physical = Vec::new();
    loop {
        physical.clear();
        // HTML §9.2 EventSource step 15.2. A read may end mid-character.
        reader.read_until(b'\n', &mut physical).await.map_err(|e| {
            SseConnectError::Recoverable(format!("SSE: failed to read header: {e}"))
        })?;
        let Some(line) = physical.strip_suffix(b"\n") else {
            return Err(if reader.limit() == 0 {
                SseConnectError::Fatal("SSE: response head too large".into())
            } else {
                SseConnectError::Recoverable("SSE: incomplete response head".into())
            });
        };
        // Elidex treats an undecodable complete field as futile to retry.
        let line = std::str::from_utf8(line)
            .map_err(|e| SseConnectError::Fatal(format!("SSE: invalid header: {e}")))?;
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() {
            break;
        }
        // RFC 9112 §5.2: unfold before interpreting a field value.
        if line.starts_with([' ', '\t']) {
            if fields.is_empty() {
                return Err(SseConnectError::Fatal(
                    "SSE: missing field before continuation".into(),
                ));
            }
            fields.push(' ');
            fields.push_str(line.trim_start_matches([' ', '\t']));
        } else {
            if !fields.is_empty() {
                fields.push('\n');
            }
            fields.push_str(line);
        }
    }
    Ok(fields)
}

/// Read and validate HTTP response status line and headers from a buffered
/// reader. Returns `Ok` result classifying the response as success or redirect.
///
/// With a sent origin, apply Fetch §4.10 to the event stream response.
async fn validate_sse_response<R: AsyncRead + Unpin>(
    reader: &mut BufReader<R>,
    cors: StreamCors<'_>,
) -> Result<SseResponseResult, SseConnectError> {
    let mut reader = reader.take(MAX_SSE_HEAD_BYTES);
    // Read the response status line (I/O error → recoverable).
    let mut status_line = String::new();
    reader.read_line(&mut status_line).await.map_err(|e| {
        SseConnectError::Recoverable(format!("SSE: failed to read status line: {e}"))
    })?;

    // Parse status code (e.g. "HTTP/1.1 200 OK\r\n").
    let parts: Vec<&str> = status_line.splitn(3, ' ').collect();
    if parts.len() < 2 {
        return Err(SseConnectError::Recoverable(format!(
            "SSE: invalid status line: {status_line}"
        )));
    }
    let status: u16 = parts[1].parse().map_err(|_| {
        SseConnectError::Recoverable(format!("SSE: invalid status code: {}", parts[1]))
    })?;

    let is_redirect = matches!(status, 301 | 302 | 303 | 307 | 308);

    let fields = read_sse_fields(&mut reader).await?;
    let mut encoded = false;
    let mut content_types = Vec::new();
    let mut location: Option<String> = None;
    let mut cors_headers = Vec::new();
    for line in fields.split('\n') {
        if let Some((name, value)) = line.split_once(':') {
            let name_lower = name.to_ascii_lowercase();
            match name_lower.as_str() {
                "content-encoding" => {
                    encoded |= value.split(',').any(|token| {
                        let name = token.trim_matches([' ', '\t']);
                        !name.is_empty() && !name.eq_ignore_ascii_case("identity")
                    });
                }
                "content-type" => content_types.push(value),
                "location" => {
                    location = Some(value.trim().to_string());
                }
                "access-control-allow-origin" | "access-control-allow-credentials" => {
                    // RFC 9112 §5.1: OWS around the field value is SP or HTAB.
                    cors_headers.push((name_lower, value.trim_matches([' ', '\t']).to_owned()));
                }
                _ => {}
            }
        }
    }

    // Fetch §4.4 step 4.4 precedes redirect handling. Elidex retains
    // its final-response check for every stream with a sent origin.
    if let Some(sent_origin) = cors.origin.filter(|_| !is_redirect || cors.tainted) {
        // HTML §9.2 EventSource constructor step 15.2 permits failing
        // when retry is futile. Elidex applies this to CORS failure.
        crate::cors::cors_check(sent_origin, &cors_headers, cors.with_credentials)
            .map_err(|error| SseConnectError::Fatal(error.message))?;
    }

    // RFC 9110 §12.5.3. The line reader only accepts identity. Reject
    // unsupported encodings before following a redirect or opening a stream.
    if encoded {
        return Err(SseConnectError::Fatal(
            "SSE: unsupported content encoding".into(),
        ));
    }

    if is_redirect {
        if let Some(loc) = location {
            return Ok(SseResponseResult::Redirect(loc));
        }
        return Err(SseConnectError::Fatal(format!(
            "SSE: HTTP {status} redirect without Location header"
        )));
    }

    // HTML §9.2 EventSource constructor step 15.3.
    if status != 200 {
        return Err(SseConnectError::Fatal(format!(
            "SSE: HTTP {status} (expected 200)"
        )));
    }

    if elidex_plugin::MimeType::extract(content_types)
        .is_none_or(|m| m.essence() != "text/event-stream")
    {
        return Err(SseConnectError::Fatal(
            "SSE: response Content-Type is not text/event-stream".to_string(),
        ));
    }

    Ok(SseResponseResult::Ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn address_policy_is_fatal_on_initial_and_redirected_streams() {
        let start = url::Url::parse("https://policy.sse-wire.test/stream").unwrap();
        let mut peer = crate::sse::test_io::register(&start);
        peer.write_all(b"HTTP/1.1 302 Found\r\nLocation: https://[::1]/events\r\n\r\n")
            .await
            .unwrap();
        for url in [start, url::Url::parse("http://127.0.0.1/events").unwrap()] {
            assert!(matches!(
                connect_sse_stream(&url, "", None, None, false, None).await,
                Err(SseConnectError::Fatal(_))
            ));
        }
    }

    async fn check_cors_headers(
        fields: &str,
        include: bool,
    ) -> Result<SseResponseResult, SseConnectError> {
        let response =
            format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n{fields}\r\n\r\n");
        validate_sse_response(
            &mut BufReader::new(response.as_bytes()),
            StreamCors {
                origin: Some("https://example.com"),
                with_credentials: include,
                tainted: true,
            },
        )
        .await
    }

    #[tokio::test]
    async fn mime_record_stream_uses_all_content_types() {
        let result = check_cors_headers(
            "Access-Control-Allow-Origin: *\r\nContent-Type: text/plain",
            false,
        )
        .await;
        assert!(matches!(result, Err(SseConnectError::Fatal(_))));
        assert!(check_cors_headers(
            "Access-Control-Allow-Origin: *\r\nContent-Type: text/plain, TEXT/EVENT-STREAM",
            false
        )
        .await
        .is_ok());
    }

    #[tokio::test]
    async fn sse_acao_rejects_case_difference() {
        assert!(matches!(
            check_cors_headers("Access-Control-Allow-Origin: https://EXAMPLE.com", false).await,
            Err(SseConnectError::Fatal(_))
        ));
    }

    #[tokio::test]
    async fn sse_rejects_duplicate_origin() {
        let fields = "Access-Control-Allow-Origin: https://other.com\r\naCcEsS-Control-Allow-Origin: https://example.com";
        assert!(matches!(
            check_cors_headers(fields, false).await,
            Err(SseConnectError::Fatal(_))
        ));
    }

    #[tokio::test]
    async fn sse_acac_requires_exact_true() {
        for value in [
            "TRUE",
            "True",
            "true\u{a0}",
            "true\r\nAccess-Control-Allow-Credentials: true",
        ] {
            let fields = format!("Access-Control-Allow-Origin: https://example.com\r\nAccess-Control-Allow-Credentials: {value}");
            assert!(
                matches!(
                    check_cors_headers(&fields, true).await,
                    Err(SseConnectError::Fatal(_))
                ),
                "{value:?}"
            );
        }
    }

    #[tokio::test]
    async fn sse_accepts_wire_ows() {
        let fields = "Access-Control-Allow-Origin:\thttps://example.com \r\nAccess-Control-Allow-Credentials: \ttrue\t";
        assert!(matches!(
            check_cors_headers(fields, true).await,
            Ok(SseResponseResult::Ok)
        ));
    }

    #[tokio::test]
    async fn sse_unfolds_fields_before_checking_the_value() {
        for continuation in [" more", "\tmore", " X-Field: more"] {
            let fields =
                format!("Access-Control-Allow-Origin: https://example.com\r\n{continuation}");
            assert!(matches!(
                check_cors_headers(&fields, false).await,
                Err(SseConnectError::Fatal(_))
            ));
        }
        let fields =
            "Access-Control-Allow-Origin:\r\n \thttps://example.com\t\r\nX-Field: x\r\n another";
        assert!(matches!(
            check_cors_headers(fields, false).await,
            Ok(SseResponseResult::Ok)
        ));
    }

    #[tokio::test]
    async fn sse_bounds_the_complete_response_head() {
        let mut response = String::from("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n");
        response.push_str(&"X: y\r\n".repeat(8_000));
        response.push_str("X: ");
        response.push_str(&"z".repeat(64 * 1024 - response.len() - 4));
        response.push_str("\r\n\r\n");
        assert!(matches!(
            validate_sse_response(
                &mut BufReader::new(response.as_bytes()),
                StreamCors::default()
            )
            .await,
            Ok(SseResponseResult::Ok)
        ));
        response.insert(response.len() - 4, 'z');
        assert!(matches!(
            validate_sse_response(
                &mut BufReader::new(response.as_bytes()),
                StreamCors::default()
            )
            .await,
            Err(SseConnectError::Fatal(_))
        ));
    }

    #[test]
    fn build_sse_request_basic() {
        let url = url::Url::parse("http://example.com/events?q=1").unwrap();
        let req = build_sse_request(&url, "example.com", &[], None);
        assert!(req.starts_with("GET /events?q=1 HTTP/1.1\r\n"));
        assert!(req.contains("Host: example.com\r\n"));
        assert!(req.contains("Accept: text/event-stream\r\n"));
        assert!(!req.contains("Origin:"));
        assert!(req.ends_with("\r\n\r\n"));
    }

    #[test]
    fn build_sse_request_with_extra_headers() {
        let url = url::Url::parse("http://example.com/stream").unwrap();
        let headers = vec![
            ("Last-Event-ID".to_string(), "99".to_string()),
            ("AcCept-Encoding".into(), "gzip".into()),
            ("Cookie".to_string(), "session=abc".to_string()),
        ];
        let req = build_sse_request(&url, "example.com", &headers, None);
        assert_eq!(
            req.to_ascii_lowercase().matches("accept-encoding:").count(),
            1
        );
        assert!(req.contains("Accept-Encoding: identity\r\n"));
        assert!(req.contains("Last-Event-ID: 99\r\n"));
        assert!(req.contains("Cookie: session=abc\r\n"));
    }

    #[test]
    fn build_sse_request_with_origin() {
        let url = url::Url::parse("http://example.com/stream").unwrap();
        let req = build_sse_request(&url, "example.com", &[], Some("http://mysite.com"));
        assert!(req.contains("Origin: http://mysite.com\r\n"));
    }

    #[test]
    fn build_sse_request_sanitizes_header_values() {
        let url = url::Url::parse("http://example.com/stream").unwrap();
        let headers = vec![(
            "Last-Event-ID".to_string(),
            "42\r\nX-Injected: yes".to_string(),
        )];
        let req = build_sse_request(&url, "example.com", &headers, None);
        assert!(req.contains("Last-Event-ID: 42X-Injected: yes\r\n"));
        assert!(!req.contains("Last-Event-ID: 42\r\nX-Injected: yes\r\n"));
    }
    #[tokio::test]
    async fn fetch_redirect_event_source() {
        let first = url::Url::parse("https://first.sse-wire.test/start").unwrap();
        let next = url::Url::parse("https://next.sse-wire.test/end").unwrap();
        let mut a = crate::sse::test_io::register(&first);
        let mut b = crate::sse::test_io::register(&next);
        a.write_all(format!("HTTP/1.1 302 Found\r\nLocation: {next}\r\n\r\n").as_bytes())
            .await
            .unwrap();
        b.write_all(b"HTTP/1.1 204 No Content\r\n\r\n")
            .await
            .unwrap();
        let (reader, end) = crate::broker::fixture(false);
        let mut handle = crate::sse::spawn_cancellable(
            first,
            None,
            None,
            Some("https://example.test".into()),
            false,
            end,
        );
        let result = reader
            .recv(&handle.event_rx, std::time::Duration::from_secs(5))
            .unwrap();
        let unused = crate::sse::test_io::remove(&next);
        assert!(matches!(
            result,
            crate::broker::NetworkToRenderer::EventSourceEvent(
                _,
                crate::sse::SseEvent::FatalError(_)
            )
        ));
        handle.thread.take().unwrap().join().unwrap();
        assert!(handle.event_rx.is_empty());
        assert!(unused.is_some());
    }

    #[tokio::test]
    async fn fetch_redirect_event_source_fields() {
        let mut bad = BufReader::new(&b"Name: \xff\r\n\r\n"[..]).take(MAX_SSE_HEAD_BYTES);
        assert!(matches!(
            read_sse_fields(&mut bad).await,
            Err(SseConnectError::Fatal(_))
        ));
        let mut partial = BufReader::new(&b"X-Label: \xe3"[..]).take(MAX_SSE_HEAD_BYTES);
        assert!(matches!(
            read_sse_fields(&mut partial).await,
            Err(SseConnectError::Recoverable(_))
        ));
        let mut eof = BufReader::new(&b"Name: value"[..]).take(MAX_SSE_HEAD_BYTES);
        assert!(matches!(
            read_sse_fields(&mut eof).await,
            Err(SseConnectError::Recoverable(_))
        ));
    }
}
