/// Classify a §13.2.3.5 input-stream parse error for `c`, if any.
///
/// Controls other than ASCII whitespace and U+0000 NULL are
/// `control-character-in-input-stream` errors; noncharacters are
/// `noncharacter-in-input-stream` errors. (U+0000 is reported per-state as
/// `unexpected-null-character`; U+000D is normalized away in
/// preprocessing. Isolated surrogates are reported during UTF-16 decoding.)
fn input_stream_error(c: char) -> Option<&'static str> {
    let code = c as u32;
    let is_control = code <= 0x1F || (0x7F..=0x9F).contains(&code);
    let is_exempt = matches!(code, 0x00 | 0x09 | 0x0A | 0x0C | 0x0D | 0x20);
    if is_control && !is_exempt {
        return Some("control-character-in-input-stream");
    }
    if is_noncharacter(code) {
        return Some("noncharacter-in-input-stream");
    }
    None
}

/// WHATWG "noncharacter" test (used by §13.2.3.5 input-stream errors and
/// the §13.2.5.84 numeric character reference end state): the
/// U+FDD0–U+FDEF block and the last two code points of every plane.
pub(in crate::tokenizer) fn is_noncharacter(code: u32) -> bool {
    (0xFDD0..=0xFDEF).contains(&code) || (code & 0xFFFE) == 0xFFFE
}

/// HTML §13.2.3.5. Only the first input error can be reached before strict
/// abort. Record it here, but report it only on consumption, after any
/// earlier syntax error. Lookahead sees an ordinary non-ASCII character.
pub(super) struct Input {
    pub(super) chars: Vec<char>,
    pub(super) first_error: Option<(usize, &'static str)>,
    // Each CRLF or supplementary scalar consumes one extra source unit.
    wide: Vec<usize>,
}

impl Input {
    pub(super) fn offset(&self, index: usize) -> usize {
        index + self.wide.partition_point(|&i| i < index)
    }
}

pub(super) fn preprocess(html: crate::Markup<'_>) -> Input {
    match html {
        crate::Markup::Scalar(s) => normalize(s.chars().map(Some), s.len()),
        crate::Markup::Units(s) => {
            normalize(char::decode_utf16(s.units()).map(Result::ok), s.len())
        }
    }
}

fn normalize(chars: impl Iterator<Item = Option<char>>, capacity: usize) -> Input {
    let mut out = Input {
        chars: Vec::with_capacity(capacity),
        first_error: None,
        wide: Vec::new(),
    };
    let mut chars = chars.peekable();
    while let Some(next) = chars.next() {
        let i = out.chars.len();
        if out.first_error.is_none() {
            let error = match next {
                Some(c) => input_stream_error(c),
                None => Some("surrogate-in-input-stream"),
            };
            out.first_error = error.map(|name| (i, name));
        }
        let mut c = next.unwrap_or(char::REPLACEMENT_CHARACTER);
        if c == '\r' {
            if chars.next_if_eq(&Some('\n')).is_some() {
                out.wide.push(i);
            }
            c = '\n';
        } else if c.len_utf16() == 2 {
            out.wide.push(i);
        }
        out.chars.push(c);
    }
    out
}
