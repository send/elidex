//! `data:` URL processor (Fetch §6).
//!
//! Parses `data:[<mediatype>][;base64],<data>` URLs into their components.

use bytes::Bytes;

use crate::error::{NetError, NetErrorKind};

/// Build the local response for a data URL (Fetch §6).
///
/// # Errors
/// Returns the data URL processing error for invalid input.
pub fn response(resolved: &url::Url) -> Result<crate::Response, NetError> {
    let parsed = parse_data_url(resolved)?;
    Ok(crate::Response {
        status: 200,
        headers: vec![("content-type".into(), parsed.media_type)],
        body: parsed.body,
        url: resolved.clone(),
        version: crate::HttpVersion::H1,
        url_list: vec![resolved.clone()],
        encoded_size: None,
        status_message: std::borrow::Cow::Borrowed(&[]),
        is_redirect_tainted: false,
        checked_cors: None,
    })
}

/// Maximum decoded data URL body size (2 MB).
const MAX_DATA_URL_BYTES: usize = 2 * 1024 * 1024;

/// Parsed data URL components.
#[derive(Clone, Debug)]
pub struct DataUrl {
    /// MIME type (e.g. `text/plain;charset=US-ASCII`).
    pub media_type: String,
    /// Decoded body bytes.
    pub body: Bytes,
}

/// Parse a `data:` URL into its media type and body.
///
/// Supports both plain text (percent-encoded) and base64 encoding.
/// Default media type is `text/plain;charset=US-ASCII` (Fetch §6 step 13).
/// Decoded body is limited to 2 MB.
pub fn parse_data_url(url: &url::Url) -> Result<DataUrl, NetError> {
    #[cfg(any(test, feature = "test-hooks"))]
    DECODE_CALLS.with(|count| count.set(count.get() + 1));
    if url.scheme() != "data" {
        return Err(NetError::new(
            NetErrorKind::InvalidDataUrl,
            format!("not a data URL: {}", url.scheme()),
        ));
    }

    // Step 2: the serialization without the scheme and the fragment. An
    // authority (`data://host/`) stays.
    let raw = &url[..url::Position::AfterQuery]["data:".len()..];

    // Split at the first comma
    let comma_pos = raw.find(',').ok_or_else(|| {
        NetError::new(
            NetErrorKind::InvalidDataUrl,
            "data URL missing comma separator",
        )
    })?;

    // Step 5: only a space can be there, as a URL holds no other whitespace.
    let header = raw[..comma_pos].trim_matches(' ');
    let data_part = &raw[comma_pos + 1..];

    let before_base64 = strip_base64_suffix(header);
    let media_type_part = before_base64.unwrap_or(header);

    // Reject if the raw data part is too large (conservative pre-check)
    if data_part.len() > MAX_DATA_URL_BYTES {
        return Err(NetError::new(
            NetErrorKind::InvalidDataUrl,
            format!(
                "data URL too large: {} bytes (limit: {MAX_DATA_URL_BYTES} decoded bytes)",
                data_part.len()
            ),
        ));
    }

    // Steps 9 and 10: percent-decoding comes first for base64 too.
    let mut body = decode_percent(data_part);
    if before_base64.is_some() {
        body = elidex_plugin::forgiving_base64_decode(&body).ok_or_else(|| {
            NetError::new(NetErrorKind::InvalidDataUrl, "data URL has invalid base64")
        })?;
    }

    if body.len() > MAX_DATA_URL_BYTES {
        return Err(NetError::new(
            NetErrorKind::InvalidDataUrl,
            format!(
                "data URL decoded body too large: {} bytes (limit: {MAX_DATA_URL_BYTES})",
                body.len()
            ),
        ));
    }

    // Fetch §6 steps 11–13.
    let prefixed;
    let input = if media_type_part.starts_with(';') {
        prefixed = format!("text/plain{media_type_part}");
        &prefixed
    } else {
        media_type_part
    };
    let media_type = elidex_plugin::MimeType::parse(input).map_or_else(
        || "text/plain;charset=US-ASCII".to_owned(),
        |mime| mime.serialize(),
    );
    Ok(DataUrl {
        media_type,
        body: Bytes::from(body),
    })
}

/// Step 10's condition and its substeps 4 to 6: the MIME type before a final `;`,
/// any spaces and "base64" in any case.
fn strip_base64_suffix(mime_type: &str) -> Option<&str> {
    let (before, last) = mime_type.rsplit_once(';')?;
    last.trim_start_matches(' ')
        .eq_ignore_ascii_case("base64")
        .then_some(before)
}

/// Decode percent-encoded data.
fn decode_percent(data: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let bytes = data.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push(hi << 4 | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(any(test, feature = "test-hooks"))]
thread_local! {
    static DECODE_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Count calls on this thread so tests can drive decoding synchronously.
#[cfg(any(test, feature = "test-hooks"))]
#[must_use]
pub fn test_decode_calls() -> usize {
    DECODE_CALLS.with(std::cell::Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_data_url() {
        let url = url::Url::parse("data:text/plain,Hello%20World").unwrap();
        let result = parse_data_url(&url).unwrap();
        assert_eq!(result.media_type, "text/plain");
        assert_eq!(result.body.as_ref(), b"Hello World");
    }

    #[test]
    fn base64_data_url() {
        let url = url::Url::parse("data:text/plain;base64,SGVsbG8=").unwrap();
        let result = parse_data_url(&url).unwrap();
        assert_eq!(result.media_type, "text/plain");
        assert_eq!(result.body.as_ref(), b"Hello");
    }

    #[test]
    fn default_media_type() {
        let url = url::Url::parse("data:,Hello").unwrap();
        let result = parse_data_url(&url).unwrap();
        assert_eq!(result.media_type, "text/plain;charset=US-ASCII");
        assert_eq!(result.body.as_ref(), b"Hello");
    }

    #[test]
    fn html_data_url() {
        let url = url::Url::parse("data:text/html,%3Ch1%3EHi%3C%2Fh1%3E").unwrap();
        let result = parse_data_url(&url).unwrap();
        assert_eq!(result.media_type, "text/html");
        assert_eq!(result.body.as_ref(), b"<h1>Hi</h1>");
    }

    #[test]
    fn missing_comma_error() {
        let url = url::Url::parse("data:text/plain").unwrap();
        let result = parse_data_url(&url);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().kind, NetErrorKind::InvalidDataUrl);
    }

    #[test]
    fn not_data_url_error() {
        let url = url::Url::parse("https://example.com").unwrap();
        let result = parse_data_url(&url);
        assert!(result.is_err());
    }

    #[test]
    fn base64_with_padding() {
        // "AB" in base64 = "QUI="
        let url = url::Url::parse("data:;base64,QUI=").unwrap();
        let result = parse_data_url(&url).unwrap();
        assert_eq!(result.media_type, "text/plain;charset=US-ASCII");
        assert_eq!(result.body.as_ref(), b"AB");
    }

    fn parse(url: &str) -> Result<DataUrl, NetError> {
        parse_data_url(&url::Url::parse(url).unwrap())
    }

    /// Fetch §6 steps 2, 9 and 10.
    #[test]
    fn base64_body_is_percent_decoded_first_and_then_forgiving() {
        for url in [
            "data:text/plain;base64,SGVsbG8=",
            "data:text/plain;base64,SGVsbG8",
            "data:text/plain;base64,SGVsbG8%3D",
            "data:text/plain;base64,SGVs%0AbG8=",
            "data:text/plain;base64,SGVs bG8=",
            "data:text/plain;base64,SGVsbG8=#fragment",
            "data:text/plain;  base64,SGVsbG8=",
            "data:text/plain;BASE64,SGVsbG8=",
            "data:text/plain;base64 ,SGVsbG8=",
            "data: text/plain;base64,SGVsbG8=",
        ] {
            let result = parse(url).unwrap_or_else(|error| panic!("{url}: {error:?}"));
            assert_eq!(result.media_type, "text/plain", "{url}");
            assert_eq!(result.body.as_ref(), b"Hello", "{url}");
        }
        // Not the last parameter, or not one: the body is text.
        for url in ["data:text/plain;base64;x=y,YQ==", "data:base64,YQ=="] {
            assert_eq!(parse(url).unwrap().body.as_ref(), b"YQ==", "{url}");
        }
    }

    #[test]
    fn malformed_base64_is_a_failure() {
        for body in ["YWJjZ", "YQ=", "YQ==YQ==", "-_-_", "%FF%FF"] {
            let error = parse(&format!("data:;base64,{body}")).unwrap_err();
            assert_eq!(error.kind, NetErrorKind::InvalidDataUrl, "{body}");
        }
    }

    /// Fetch §6 steps 11–13, MIME Sniffing §§4.4–4.5.
    #[test]
    fn data_mime_record() {
        for (input, expected) in [
            ("bad", "text/plain;charset=US-ASCII"),
            ("text/;x=y", "text/plain;charset=US-ASCII"),
            (";CHARSET=UTF-8", "text/plain;charset=UTF-8"),
            ("IMAGE/PNG;bare;X=one;x=two", "image/png;x=one"),
            ("TEXT/CSS;X=a b;base64", "text/css;x=\"a b\""),
        ] {
            let result = parse(&format!("data:{input},YQ==")).unwrap();
            assert_eq!(result.media_type, expected, "{input}");
        }
    }

    /// Fetch §6 step 11.
    #[test]
    fn parameters_alone_are_those_of_text_plain() {
        for url in ["data:;charset=utf-8,YQ", "data:;charset=utf-8;base64,WVE="] {
            let result = parse(url).unwrap();
            assert_eq!(result.media_type, "text/plain;charset=utf-8", "{url}");
            assert_eq!(result.body.as_ref(), b"YQ", "{url}");
        }
    }

    /// Fetch §6 step 2 excludes the scheme and no more.
    #[test]
    fn an_authority_is_part_of_the_input() {
        let url = url::Url::parse("data://a,b/c").unwrap();
        assert_eq!(url.as_str(), "data://a,b/c");
        let result = parse_data_url(&url).unwrap();
        assert_eq!(result.media_type, "text/plain;charset=US-ASCII");
        assert_eq!(result.body.as_ref(), b"b/c");
    }

    #[test]
    fn a_fragment_is_not_part_of_the_body() {
        assert_eq!(
            parse("data:text/plain,a?b#c").unwrap().body.as_ref(),
            b"a?b"
        );
    }
}
