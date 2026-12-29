//! XHR §3.6.4–5. Fetch has already filtered the exposed field list.
use crate::Response;
use std::collections::BTreeMap;

impl Response {
    /// XHR §3.6.4 and Fetch §2.2.2, get a header by name.
    #[must_use]
    pub fn header(&self, name: &[u8]) -> Option<Vec<u8>> {
        let mut result = None;
        for (field, value) in &self.headers {
            if field.as_bytes().eq_ignore_ascii_case(name) {
                append(&mut result, value);
            }
        }
        result
    }

    /// XHR §3.6.5. Group by the uppercase sort key, preserving field
    /// order within a group. Set-Cookie is absent after Fetch filtering.
    #[must_use]
    pub fn all_headers(&self) -> Vec<u8> {
        let mut groups = BTreeMap::new();
        for (name, value) in &self.headers {
            append(groups.entry(name.to_ascii_uppercase()).or_default(), value);
        }
        let mut output = Vec::new();
        for (name, value) in groups {
            output.extend_from_slice(name.to_ascii_lowercase().as_bytes());
            output.extend_from_slice(b": ");
            output.extend(value.unwrap_or_default());
            output.extend_from_slice(b"\r\n");
        }
        output
    }
}

fn append(result: &mut Option<Vec<u8>>, value: &[u8]) {
    if let Some(bytes) = result {
        bytes.extend_from_slice(b", ");
        bytes.extend_from_slice(value);
    } else {
        *result = Some(value.to_vec());
    }
}

use crate::{Error, Machine, State};
use elidex_plugin::MimeType;
use encoding_rs::{Encoding, UTF_8};

impl Machine {
    /// XHR §3.6.6. An override persists across open().
    pub fn override_mime_type(&mut self, value: &str) -> Result<(), Error> {
        if matches!(self.state, State::Loading | State::Done) {
            return Err(Error::InvalidState);
        }
        self.override_mime =
            MimeType::parse(value).or_else(|| MimeType::parse("application/octet-stream"));
        Ok(())
    }

    /// XHR §3.6, get a response MIME type.
    fn response_mime(&self) -> MimeType {
        self.response
            .as_ref()
            .and_then(|r| {
                MimeType::extract(
                    r.headers
                        .iter()
                        .filter(|(name, _)| name.eq_ignore_ascii_case("content-type"))
                        .map(|(_, bytes)| {
                            bytes.iter().copied().map(char::from).collect::<String>()
                        }),
                )
            })
            .unwrap_or_else(|| MimeType::parse("text/xml").expect("valid default MIME type"))
    }

    /// XHR §3.6, get a final MIME type.
    #[must_use]
    pub fn final_mime(&self) -> MimeType {
        self.override_mime
            .clone()
            .unwrap_or_else(|| self.response_mime())
    }

    /// XHR §3.6. A null body and an empty byte stream are distinct even
    /// when another transfer has appended bytes to the received buffer.
    #[must_use]
    pub fn response_bytes(&self) -> Option<&[u8]> {
        (self.response.is_some() && !self.null_body).then_some(self.received())
    }

    /// XHR §3.6, get a text response and get a final encoding. The binding
    /// checks responseType and passes true for the empty string only.
    #[must_use]
    pub fn text_response(&self, empty_type: bool) -> std::borrow::Cow<'_, str> {
        let Some(bytes) = self.response_bytes() else {
            return "".into();
        };
        if !matches!(self.state, State::Loading | State::Done) {
            return "".into();
        }
        let response = self.response_mime();
        let override_type = self.override_mime.as_ref();
        let label = override_type
            .and_then(|m| m.parameter("charset"))
            .or_else(|| response.parameter("charset"));
        let essence = override_type.unwrap_or(&response).essence();
        let xml = matches!(essence, "text/xml" | "application/xml") || essence.ends_with("+xml");
        let encoding = label
            .and_then(|name| Encoding::for_label(name.as_bytes()))
            .or_else(|| {
                if empty_type && xml {
                    xml_encoding(bytes)
                } else {
                    None
                }
            })
            .unwrap_or(UTF_8);
        encoding.decode(bytes).0
    }
}

// XML 1.0 §4.3.3 and Appendix F. Encoding::decode handles BOMs.
// An ASCII-compatible declaration must precede all document content.
fn xml_encoding(bytes: &[u8]) -> Option<&'static Encoding> {
    if bytes.starts_with(b"\x00<\x00?") {
        return Some(encoding_rs::UTF_16BE);
    }
    if bytes.starts_with(b"<\x00?\x00") {
        return Some(encoding_rs::UTF_16LE);
    }
    let decl = bytes.strip_prefix(b"<?xml")?;
    let end = decl.windows(2).position(|x| x == b"?>")?;
    let mut rest = std::str::from_utf8(&decl[..end]).ok()?;
    let ws = [' ', '\t', '\n', '\r'];
    for name in ["version", "encoding"] {
        if !rest.starts_with(ws) {
            return None;
        }
        rest = rest
            .trim_start_matches(ws)
            .strip_prefix(name)?
            .trim_start_matches(ws)
            .strip_prefix('=')?
            .trim_start_matches(ws);
        let quote = rest.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
        let (value, tail) = rest[1..].split_once(quote)?;
        if name == "encoding" {
            return Encoding::for_label(value.as_bytes());
        }
        rest = tail;
    }
    None
}
