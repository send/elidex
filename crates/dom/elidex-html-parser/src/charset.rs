//! Character encoding detection and transcoding.
//!
//! Detects encoding from BOM, HTTP charset hint, or byte prescan,
//! then decodes bytes to UTF-8 via `encoding_rs`.

use encoding_rs::Encoding;

/// Maximum number of bytes to prescan for `<meta charset>` declarations.
const PRESCAN_LIMIT: usize = 1024;

/// Result of encoding detection and decoding.
#[derive(Debug, Clone)]
pub struct DecodeResult {
    /// UTF-8 text produced from the input bytes.
    pub text: String,
    /// Canonical encoding name (e.g. `"UTF-8"`, `"Shift_JIS"`).
    pub encoding: &'static str,
    /// How the encoding was determined.
    pub confidence: EncodingConfidence,
}

/// Confidence level of encoding detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodingConfidence {
    /// BOM or HTTP `charset` hint — authoritative source.
    Definite,
    /// `<meta>` tag or fallback default — may be wrong.
    Tentative,
}

/// Detect encoding and decode `bytes` to UTF-8.
///
/// HTML §13.2.3.2, determining the character encoding. A BOM takes
/// precedence over the transport encoding. Without either, prescan the
/// first 1024 bytes for meta or XML declarations, then fall back to UTF-8.
#[must_use]
pub fn detect_and_decode(bytes: &[u8], charset_hint: Option<&str>) -> DecodeResult {
    if let Some((encoding, length)) = Encoding::for_bom(bytes) {
        return decode_with(&bytes[length..], encoding, EncodingConfidence::Definite);
    }
    if let Some(encoding) = charset_hint.and_then(|hint| Encoding::for_label(hint.as_bytes())) {
        return decode_with(bytes, encoding, EncodingConfidence::Definite);
    }

    let scan = &bytes[..bytes.len().min(PRESCAN_LIMIT)];
    let encoding = prescan(scan).unwrap_or(encoding_rs::UTF_8);
    decode_with(bytes, encoding, EncodingConfidence::Tentative)
}

/// Decode `bytes` using `encoding` without BOM sniffing.
fn decode_with(
    bytes: &[u8],
    encoding: &'static Encoding,
    confidence: EncodingConfidence,
) -> DecodeResult {
    let mut decoder = encoding.new_decoder_without_bom_handling();
    let max_len = decoder
        .max_utf8_buffer_length(bytes.len())
        .unwrap_or(bytes.len().saturating_mul(4));
    let mut output = String::with_capacity(max_len);
    let (result, _read, _had_errors) = decoder.decode_to_string(bytes, &mut output, true);
    debug_assert!(
        result == encoding_rs::CoderResult::InputEmpty,
        "decoder output buffer too small"
    );
    DecodeResult {
        text: output,
        encoding: encoding.name(),
        confidence,
    }
}

/// HTML §13.2.3.2, prescan steps 1–2. Exhaustion anywhere in the loop,
/// including inside an attribute, falls back to the same case-sensitive bytes.
fn prescan(bytes: &[u8]) -> Option<&'static Encoding> {
    if bytes.starts_with(b"<\0?\0x\0") {
        return Some(encoding_rs::UTF_16LE);
    }
    if bytes.starts_with(b"\0<\0?\0x") {
        return Some(encoding_rs::UTF_16BE);
    }
    scan_tags(&bytes.to_ascii_lowercase()).or_else(|| xml_encoding(bytes))
}

/// Prescan steps 3–4. ASCII folding also implements the case conversion
/// in “get an attribute”. No byte needs to be valid UTF-8.
fn scan_tags(mut rest: &[u8]) -> Option<&'static Encoding> {
    loop {
        rest = &rest[rest.iter().position(|&b| b == b'<')?..];
        let name = rest.strip_prefix(b"</").unwrap_or(&rest[1..]);
        if rest.starts_with(b"<!--") {
            // The two opening hyphens can also end the comment.
            rest = after(rest, b"-->")?;
        } else if rest.starts_with(b"<meta")
            && rest
                .get(5)
                .is_some_and(|b| b.is_ascii_whitespace() || *b == b'/')
        {
            // Meta steps 1–10. Only these three names affect processing.
            // Preserve the first value, even if it is empty.
            rest = &rest[5..];
            let (mut pragma, mut content, mut charset) = (None, None, None);
            while let Some((name, value)) = attribute(&mut rest) {
                match name {
                    b"http-equiv" => {
                        pragma.get_or_insert(value);
                    }
                    b"content" => {
                        content.get_or_insert(value);
                    }
                    b"charset" => {
                        charset.get_or_insert(value);
                    }
                    _ => {}
                }
            }
            rest = rest.strip_prefix(b">")?;
            // Steps 11–13. A present charset overrides content even on failure.
            let encoding = match charset {
                Some(label) => Encoding::for_label(label),
                None if pragma == Some(b"content-type".as_slice()) => {
                    content.and_then(content_encoding)
                }
                None => None,
            };
            // Steps 14–16.
            if let Some(enc) = encoding {
                return Some(if enc == encoding_rs::X_USER_DEFINED {
                    encoding_rs::WINDOWS_1252
                } else {
                    map_utf16(enc)
                });
            }
        } else if name.first().is_some_and(u8::is_ascii_alphabetic) {
            rest = &rest[rest
                .iter()
                .position(|&b| b.is_ascii_whitespace() || b == b'>')?..];
            while attribute(&mut rest).is_some() {}
            rest = rest.strip_prefix(b">")?;
        } else if matches!(rest.get(1), Some(b'!' | b'/' | b'?')) {
            rest = after(rest, b">")?;
        } else {
            rest = &rest[1..];
        }
    }
}

/// HTML §13.2.3.2, get an attribute. Leave the closing '>' for the
/// caller so it can distinguish a complete tag from an exhausted window.
fn attribute<'a>(rest: &mut &'a [u8]) -> Option<(&'a [u8], &'a [u8])> {
    // Steps 1–5. A leading '=' belongs to the name.
    *rest = rest.trim_ascii_start();
    while let Some(tail) = rest.strip_prefix(b"/") {
        *rest = tail.trim_ascii_start();
    }
    if *rest.first()? == b'>' {
        return None;
    }
    let end = rest[1..]
        .iter()
        .position(|&b| b.is_ascii_whitespace() || matches!(b, b'=' | b'/' | b'>'))
        .map_or(rest.len(), |i| i + 1);
    let (name, tail) = rest.split_at(end);
    // Steps 6–9.
    *rest = tail.trim_ascii_start();
    let Some(tail) = rest.strip_prefix(b"=") else {
        return Some((name, b""));
    };
    *rest = tail.trim_ascii_start();
    // Steps 10–12. A slash is data in an unquoted value.
    if let Some((&quote @ (b'"' | b'\''), tail)) = rest.split_first() {
        let end = tail.iter().position(|&b| b == quote).unwrap_or(tail.len());
        *rest = tail.get(end + 1..).unwrap_or_default();
        Some((name, &tail[..end]))
    } else {
        let end = rest
            .iter()
            .position(|&b| b.is_ascii_whitespace() || b == b'>')
            .unwrap_or(rest.len());
        let (value, tail) = rest.split_at(end);
        *rest = tail;
        Some((name, value))
    }
}

fn after<'a>(bytes: &'a [u8], needle: &[u8]) -> Option<&'a [u8]> {
    let index = bytes.windows(needle.len()).position(|w| w == needle)?;
    Some(&bytes[index + needle.len()..])
}

/// HTML #algorithm-for-extracting-a-character-encoding-from-a-meta-element.
fn content_encoding(mut input: &[u8]) -> Option<&'static Encoding> {
    // Steps 1–5. Resume searching only if '=' was absent.
    loop {
        input = after(input, b"charset")?.trim_ascii_start();
        if let Some(tail) = input.strip_prefix(b"=") {
            input = tail.trim_ascii_start();
            break;
        }
    }
    // Step 6.
    let label = if let Some((&quote @ (b'"' | b'\''), tail)) = input.split_first() {
        &tail[..tail.iter().position(|&b| b == quote)?]
    } else {
        input
            .split(|&b| b.is_ascii_whitespace() || b == b';')
            .next()?
    };
    Encoding::for_label(label)
}

/// HTML §13.2.3.2, get an XML encoding.
fn xml_encoding(bytes: &[u8]) -> Option<&'static Encoding> {
    // Steps 1–5.
    let rest = bytes.strip_prefix(b"<?xml")?;
    let declaration = &rest[..rest.iter().position(|&b| b == b'>')?];
    let rest = after(declaration, b"encoding")?;
    // Steps 6–9 allow all ASCII controls.
    let rest = rest
        .get(rest.iter().position(|&b| b > b' ')?..)?
        .strip_prefix(b"=")?;
    let rest = &rest[rest.iter().position(|&b| b > b' ')?..];
    // Steps 10–18.
    let (&quote @ (b'"' | b'\''), tail) = rest.split_first()? else {
        return None;
    };
    let label = &tail[..tail.iter().position(|&b| b == quote)?];
    if label.iter().any(|&b| b <= b' ') {
        return None;
    }
    Encoding::for_label(label).map(map_utf16)
}

fn map_utf16(enc: &'static Encoding) -> &'static Encoding {
    if enc == encoding_rs::UTF_16LE || enc == encoding_rs::UTF_16BE {
        encoding_rs::UTF_8
    } else {
        enc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_utf8_no_bom() {
        let result = detect_and_decode(b"<html><body>Hello</body></html>", None);
        assert_eq!(result.encoding, "UTF-8");
        assert_eq!(result.confidence, EncodingConfidence::Tentative);
        assert!(result.text.contains("Hello"));
    }

    #[test]
    fn detect_utf8_bom() {
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(b"<html><body>Hello</body></html>");
        let result = detect_and_decode(&bytes, None);
        assert_eq!(result.encoding, "UTF-8");
        assert_eq!(result.confidence, EncodingConfidence::Definite);
        // BOM stripped.
        assert!(!result.text.starts_with('\u{FEFF}'));
        assert!(result.text.contains("Hello"));
    }

    #[test]
    fn detect_utf16le_bom() {
        let bytes: Vec<u8> = vec![
            0xFF, 0xFE, // BOM
            b'H', 0x00, b'i', 0x00,
        ];
        let result = detect_and_decode(&bytes, None);
        assert_eq!(result.encoding, "UTF-16LE");
        assert_eq!(result.confidence, EncodingConfidence::Definite);
        assert!(result.text.contains("Hi"));
    }

    #[test]
    fn detect_utf16be_bom() {
        let bytes: Vec<u8> = vec![
            0xFE, 0xFF, // BOM
            0x00, b'H', 0x00, b'i',
        ];
        let result = detect_and_decode(&bytes, None);
        assert_eq!(result.encoding, "UTF-16BE");
        assert_eq!(result.confidence, EncodingConfidence::Definite);
        assert!(result.text.contains("Hi"));
    }

    #[test]
    fn detect_meta_charset() {
        let html = br#"<html><head><meta charset="Shift_JIS"></head></html>"#;
        let result = detect_and_decode(html, None);
        assert_eq!(result.encoding, "Shift_JIS");
        assert_eq!(result.confidence, EncodingConfidence::Tentative);
    }

    #[test]
    fn detect_meta_http_equiv() {
        let html = br#"<html><head><meta http-equiv="Content-Type" content="text/html; charset=EUC-JP"></head></html>"#;
        let result = detect_and_decode(html, None);
        assert_eq!(result.encoding, "EUC-JP");
        assert_eq!(result.confidence, EncodingConfidence::Tentative);
    }

    #[test]
    fn hint_overrides_meta() {
        let html = br#"<html><head><meta charset="Shift_JIS"></head></html>"#;
        let result = detect_and_decode(html, Some("EUC-JP"));
        assert_eq!(result.encoding, "EUC-JP");
        assert_eq!(result.confidence, EncodingConfidence::Definite);
    }

    #[test]
    fn bom_overrides_hint() {
        let result = detect_and_decode(b"\xef\xbb\xbf\xc3\xa9", Some("windows-1252"));
        assert_eq!(result.encoding, "UTF-8");
        assert_eq!(result.confidence, EncodingConfidence::Definite);
        assert_eq!(result.text, "é");
        for bytes in [b"\xff\xfe\xe9\x00", b"\xfe\xff\x00\xe9"] {
            assert_eq!(detect_and_decode(bytes, Some("UTF-8")).text, "é");
        }
    }

    #[test]
    fn prescan_skips_comments_before_meta() {
        let result = detect_and_decode(
            b"<!--<meta charset=windows-1252>--><meta charset=utf-8>\xc3\xa9",
            None,
        );
        assert_eq!(result.encoding, "UTF-8");
        assert!(result.text.ends_with('é'));
        for prefix in ["<!-->", "<!----><!-- -->", "<div title='<!--'>"] {
            let html = format!("{prefix}<meta charset=windows-1252>");
            assert_eq!(
                detect_and_decode(html.as_bytes(), None).encoding,
                "windows-1252"
            );
        }
        assert_eq!(
            detect_and_decode(b"<!--<meta charset=windows-1252>", None).encoding,
            "UTF-8"
        );
    }

    #[test]
    fn transcode_shift_jis() {
        // "日本語" in Shift_JIS
        let sjis_bytes: &[u8] = &[0x93, 0xFA, 0x96, 0x7B, 0x8C, 0xEA];
        let result = detect_and_decode(sjis_bytes, Some("Shift_JIS"));
        assert_eq!(result.text, "日本語");
        assert_eq!(result.encoding, "Shift_JIS");
    }

    #[test]
    fn transcode_euc_jp() {
        // "日本" in EUC-JP
        let euc_bytes: &[u8] = &[0xC6, 0xFC, 0xCB, 0xDC];
        let result = detect_and_decode(euc_bytes, Some("EUC-JP"));
        assert_eq!(result.text, "日本");
        assert_eq!(result.encoding, "EUC-JP");
    }

    #[test]
    fn replacement_char_on_invalid() {
        let bytes: &[u8] = &[0x80, 0x81, 0x82];
        let result = detect_and_decode(bytes, Some("UTF-8"));
        assert!(result.text.contains('\u{FFFD}'));
    }

    #[test]
    fn prescan_limit_1024() {
        let mut html = vec![b' '; 1100];
        let meta = br#"<meta charset="Shift_JIS">"#;
        html[1050..1050 + meta.len()].copy_from_slice(meta);
        let result = detect_and_decode(&html, None);
        assert_eq!(result.encoding, "UTF-8");
        assert_eq!(result.confidence, EncodingConfidence::Tentative);
    }
    #[test]
    fn meta_encoding_remapping() {
        for (label, expected) in [
            ("utf-16", "UTF-8"),
            ("utf-16be", "UTF-8"),
            ("x-user-defined", "windows-1252"),
        ] {
            for tag in [
                format!("<meta/charset={label}>"),
                format!("<meta content='charset={label}' http-equiv=content-type>"),
            ] {
                assert_eq!(detect_and_decode(tag.as_bytes(), None).encoding, expected);
            }
        }
        assert_eq!(detect_and_decode(b"H\0", Some("utf-16")).text, "H");
    }

    #[test]
    fn invalid_label_allows_next_meta() {
        let html = b"<meta/charset=bad><meta charset=windows-1252>\xe9";
        assert!(detect_and_decode(html, None).text.ends_with('é'));
    }

    #[test]
    fn first_attribute_wins_even_without_value() {
        for html in [
            "<meta charset /charset=windows-1252>",
            "<meta charset/CHARSET=windows-1252>",
            "<meta charset=bad content='charset=windows-1252' http-equiv=content-type>",
        ] {
            assert_eq!(detect_and_decode(html.as_bytes(), None).encoding, "UTF-8");
        }
    }

    #[test]
    fn prescan_requires_complete_tag() {
        for prefix in [
            "<meta/charset=windows-1252",
            "<meta charset='windows-1252",
            "<meta charset=windows-1252 title='>",
        ] {
            let html = format!("{}{prefix}x'>", " ".repeat(PRESCAN_LIMIT - prefix.len()));
            assert_eq!(detect_and_decode(html.as_bytes(), None).encoding, "UTF-8");
        }
        let tag = "<meta charset=windows-1252>";
        let html = format!("{}{tag}", " ".repeat(PRESCAN_LIMIT - tag.len()));
        assert_eq!(
            detect_and_decode(html.as_bytes(), None).encoding,
            "windows-1252"
        );
    }

    #[test]
    fn content_charset_uses_ascii_bytes() {
        let html =
            br#"<meta/http-equiv=content-type content="charset = utf-8; charset=windows-1252">"#;
        assert_eq!(detect_and_decode(html, None).encoding, "UTF-8");
        let html =
            b"<meta http-equiv=content-type content='\xff charsetX charset = \"windows-1252\"'>";
        assert_eq!(detect_and_decode(html, None).encoding, "windows-1252");
        let html = b"<meta http-equiv=content-type content='charset=\xc2\xa0windows-1252'>";
        assert_eq!(detect_and_decode(html, None).encoding, "UTF-8");
    }

    #[test]
    fn xml_declaration_prescan() {
        let xml = b"<?xml version=\"1.0\" encoding=\"windows-1252\"?><!--<meta charset=windows-1252>-->\xe9";
        assert!(detect_and_decode(xml, None).text.ends_with('é'));
        for (bytes, expected) in [(b"<\0?\0x\0", "UTF-16LE"), (b"\0<\0?\0x", "UTF-16BE")] {
            assert_eq!(detect_and_decode(bytes, None).encoding, expected);
        }
        for xml in [
            "<?XML encoding='windows-1252'>",
            "<?xml encoding=' windows-1252'>",
            "<?xml encoding='utf-16'>",
            "<?xml encoding='windows-1252'><meta charset=utf-8>",
        ] {
            assert_eq!(detect_and_decode(xml.as_bytes(), None).encoding, "UTF-8");
        }
        assert_eq!(
            detect_and_decode(
                b"<?xml encoding\x01=\0'windows-1252'><meta charset=utf-8",
                None
            )
            .encoding,
            "windows-1252"
        );
    }
}
