/// Classify a §13.2.3.5 input-stream parse error for `c`, if any.
///
/// Controls other than ASCII whitespace and U+0000 NULL are
/// `control-character-in-input-stream` errors; noncharacters are
/// `noncharacter-in-input-stream` errors. (U+0000 is reported per-state as
/// `unexpected-null-character`; U+000D is normalized away in
/// preprocessing; surrogates cannot occur in a Rust `&str`.)
pub(super) fn input_stream_error(c: char) -> Option<&'static str> {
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

/// WHATWG HTML §13.2.3.5 "Preprocessing the input stream": normalize
/// newlines so that every U+000D CARRIAGE RETURN, whether or not followed
/// by U+000A LINE FEED, becomes a single U+000A. Charset decoding
/// (§13.2.3.1–4) is out of scope — strict mode takes `&str` input.
pub(super) fn preprocess(html: &str) -> Vec<char> {
    let mut out = Vec::with_capacity(html.len());
    let mut chars = html.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push('\n');
        } else {
            out.push(c);
        }
    }
    out
}
