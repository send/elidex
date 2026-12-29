//! MIME Sniffing §§4.4–4.5, parsing and serializing a MIME type.

use std::collections::HashSet;

const WHITESPACE: [char; 4] = [' ', '\t', '\r', '\n'];

/// MIME Sniffing §3, a nonempty sequence of HTTP token code points.
#[must_use]
pub fn is_http_token(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

/// Fetch §2.2.2, get, decode, and split a header value, step 5.
/// Input is already isomorphically decoded. Keep quoted strings and escapes
/// intact and trim only HTTP tabs and spaces around each part.
pub fn split_header_value(value: &str) -> impl Iterator<Item = &str> {
    let mut quoted = false;
    let mut escaped = false;
    value
        .split(move |c| {
            if escaped {
                escaped = false;
            } else if quoted && c == '\\' {
                escaped = true;
            } else if c == '"' {
                quoted = !quoted;
            }
            !quoted && c == ','
        })
        .map(|item| item.trim_matches([' ', '\t']))
}

/// A MIME type record. The essence stores the lowercase type and subtype
/// separated by a slash. Parameters retain their order of first occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MimeType {
    essence: String,
    parameters: Vec<(String, String)>,
}

impl MimeType {
    /// XHR §3.5.6 step 4. Rewrite only an existing non-UTF-8 charset.
    pub fn ensure_utf8_charset(&mut self) -> bool {
        if let Some((_, label)) = self.parameters.iter_mut().find(|(k, _)| k == "charset") {
            if !label.eq_ignore_ascii_case("UTF-8") {
                *label = "UTF-8".to_owned();
                return true;
            }
        }
        false
    }

    /// MIME Sniffing §4.4. A malformed parameter is skipped independently.
    #[must_use]
    pub fn parse(input: &str) -> Option<Self> {
        let (top, rest) = input.trim_matches(WHITESPACE).split_once('/')?;
        let (sub, mut rest) = rest.split_at(rest.find(';').unwrap_or(rest.len()));
        let sub = sub.trim_end_matches(WHITESPACE);
        if !is_http_token(top) || !is_http_token(sub) {
            return None;
        }
        let mut essence = format!("{top}/{sub}");
        essence.make_ascii_lowercase();
        let mut parameters = Vec::new();
        let mut names = HashSet::new();
        while let Some(after) = rest.strip_prefix(';') {
            let after = after.trim_start_matches(WHITESPACE);
            let Some(end) = after.find([';', '=']) else {
                break;
            };
            let (name, tail) = after.split_at(end);
            rest = tail;
            let Some(value) = tail.strip_prefix('=') else {
                continue;
            };
            let (value, tail) = if let Some(quoted) = value.strip_prefix('"') {
                let (value, suffix) = collect_quoted(quoted);
                (value, &suffix[suffix.find(';').unwrap_or(suffix.len())..])
            } else {
                let (value, tail) = value.split_at(value.find(';').unwrap_or(value.len()));
                let value = value.trim_end_matches(WHITESPACE);
                if value.is_empty() {
                    rest = tail;
                    continue;
                }
                (value.to_owned(), tail)
            };
            rest = tail;
            if is_http_token(name)
                && value
                    .chars()
                    .all(|c| matches!(c, '\t' | ' '..='~' | '\u{80}'..='\u{ff}'))
            {
                let name = name.to_ascii_lowercase();
                if names.insert(name.clone()) {
                    parameters.push((name, value));
                }
            }
        }
        Some(Self {
            essence,
            parameters,
        })
    }

    /// Fetch §3.5, extract a MIME type from Content-Type values in header order.
    /// Combine before splitting so quotes can span field lines (§2.2.2).
    #[must_use]
    pub fn extract(values: impl IntoIterator<Item = impl AsRef<str>>) -> Option<Self> {
        let mut values = values.into_iter();
        let mut combined = values.next()?.as_ref().to_owned();
        for value in values {
            combined.push_str(", ");
            combined.push_str(value.as_ref());
        }
        let mut last: Option<Self> = None;
        let mut charset = None;
        for mime in split_header_value(&combined).filter_map(Self::parse) {
            if mime.essence == "*/*" {
                continue;
            }
            // Step 6.4 remembers the first charset on an essence change.
            if last
                .as_ref()
                .is_none_or(|prior| prior.essence != mime.essence)
            {
                charset = mime.parameter("charset").map(str::to_owned);
            }
            last = Some(mime);
        }
        // Step 6.5 only affects the returned record.
        let mut mime = last?;
        if let Some(value) = charset.filter(|_| mime.parameter("charset").is_none()) {
            mime.parameters.push(("charset".into(), value));
        }
        Some(mime)
    }

    /// MIME Sniffing §4.2, the type and subtype without parameters.
    #[must_use]
    pub fn essence(&self) -> &str {
        &self.essence
    }

    /// Look up a parameter by its ASCII case-insensitive name.
    #[must_use]
    pub fn parameter(&self, name: &str) -> Option<&str> {
        self.parameters
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// MIME Sniffing §4.5, serialize a MIME type.
    #[must_use]
    pub fn serialize(&self) -> String {
        let mut output = self.essence.clone();
        for (name, value) in &self.parameters {
            output.push(';');
            output.push_str(name);
            output.push('=');
            if is_http_token(value) {
                output.push_str(value);
            } else {
                output.push('"');
                for c in value.chars() {
                    if matches!(c, '"' | '\\') {
                        output.push('\\');
                    }
                    output.push(c);
                }
                output.push('"');
            }
        }
        output
    }
}

/// Fetch §2.2, collect an HTTP quoted string with extract-value set to true.
/// The opening quote has already been consumed.
fn collect_quoted(input: &str) -> (String, &str) {
    let mut chars = input.chars();
    let mut value = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => value.push(chars.next().unwrap_or('\\')),
            _ => value.push(c),
        }
    }
    (value, chars.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mime_record_header_order() {
        for (values, expected) in [
            (
                ["a/b;charset=A", "a/b;charset=B, */*, a/b;x=1"],
                "a/b;x=1;charset=A",
            ),
            (["a/b;charset=A", "x/y, a/b"], "a/b"),
            (["a/b", "a/b;charset=B,a/b"], "a/b"),
            (["a/b;charset=A", "a/b;charset=B"], "a/b;charset=B"),
            (["a/b;x=\"one", "two\""], "a/b;x=\"one, two\""),
        ] {
            assert_eq!(MimeType::extract(values).unwrap().serialize(), expected);
        }
        assert!(MimeType::extract(["bad", "*/*"]).is_none());
    }

    #[test]
    fn mime_record_round_trip() {
        for (input, expected) in [
            (" \tTeXT/HTML \r\n; ;x; A=1;b=2;a=3 ", "text/html;a=1;b=2"),
            (
                r#"text/html;charset="shift_jis"iso-2022-jp"#,
                "text/html;charset=shift_jis",
            ),
            (
                r#"a/b;X="a;\"b\\c";Y="token""#,
                r#"a/b;x="a;\"b\\c";y=token"#,
            ),
            (r#"a/b;missing=;empty="";empty=later"#, r#"a/b;empty="""#),
            ("a/b;bad name=1;x =2;=3;y= a b ", "a/b;y=\" a b\""),
            ("a/b;x=\u{80}ÿ;y=Ā;z=\u{7f};z=ok", "a/b;x=\"\u{80}ÿ\";z=ok"),
            ("a/b;x=\"abc\\", "a/b;x=\"abc\\\\\""),
            ("a/b;x=\t;X=ok;ü=1;y=a\tb", "a/b;x=ok;y=\"a\tb\""),
            (r#"a/b;;;x=a"b;y="#, r#"a/b;x="a\"b""#),
            (r#"a/b;x=a"b;y"#, r#"a/b;x="a\"b""#),
            ("*/*", "*/*"),
        ] {
            let record = MimeType::parse(input).unwrap();
            assert_eq!(record.serialize(), expected, "{input}");
            assert_eq!(MimeType::parse(expected).unwrap(), record);
        }
        for invalid in [
            "", "/", "/b", "a/", "a /b", "a/ b", "a/b/c", "é/b", "a/ÿ", "a/b\u{b}",
        ] {
            assert!(MimeType::parse(invalid).is_none(), "{invalid}");
        }
    }
}
