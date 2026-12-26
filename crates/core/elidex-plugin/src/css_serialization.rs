//! Serialization shared by style attributes and stylesheet rules.
use cssparser::{Parser, ParserInput};

/// CSS Variables 1 §2 and §3.2: custom and pending values keep authored tokens.
#[must_use]
pub fn retains_authored_tokens(value: &crate::CssValue) -> bool {
    matches!(
        value,
        crate::CssValue::Custom(_) | crate::CssValue::Pending(_)
    )
}

/// CSSOM §6.6.1: emit one declaration. The block owns the separator.
/// Escape literal custom names (CSSOM §2.1) and close authored tokens
/// before appending the priority or any subsequent declaration.
pub fn push_declaration(
    out: &mut String,
    name: &str,
    value: &str,
    authored: bool,
    important: bool,
) {
    if name.starts_with("--") {
        cssparser::serialize_identifier(name, out).expect("writing to a string");
    } else {
        out.push_str(name);
    }
    out.push_str(": ");
    if authored {
        out.push_str(&complete_body(value));
    } else {
        out.push_str(value);
    }
    if important {
        out.push_str(" !important");
    }
}

/// CSS Syntax 3 §5.5.9. EOF implicitly closes blocks. Materialize those
/// closers before CSSOM appends another declaration or rule, including an unfinished token
/// which would otherwise consume them. Only the leaf reaching EOF needs this.
#[must_use]
pub fn complete_body(body: &str) -> String {
    use cssparser::Token;
    let mut out = body.to_owned();
    let mut input = ParserInput::new(body);
    let mut pending = Vec::new();
    loop {
        // Keep the tokenizer position, but start a fresh parser for each token
        // so an opener does not skip its contents on the next call. The stack
        // stays iterative even for deeply nested, untrusted component values.
        let mut parser = Parser::new(&mut input);
        let start = parser.position();
        let Ok(token) = parser.next_including_whitespace_and_comments().cloned() else {
            break;
        };
        match token {
            Token::CurlyBracketBlock => pending.push('}'),
            Token::SquareBracketBlock => pending.push(']'),
            Token::Function(_) | Token::ParenthesisBlock => pending.push(')'),
            Token::CloseCurlyBracket | Token::CloseSquareBracket | Token::CloseParenthesis => {
                if pending
                    .last()
                    .is_some_and(|&end| parser.slice_from(start).starts_with(end))
                {
                    pending.pop();
                }
            }
            _ if parser.position().byte_index() == body.len() => {
                finish_token(&token, parser.slice_from(start), &mut out);
            }
            _ => {}
        }
    }
    out.extend(pending.into_iter().rev());
    out
}

fn finish_token(token: &cssparser::Token<'_>, raw: &str, out: &mut String) {
    use cssparser::Token;
    let escaped = |text: &str| text.bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1;
    let closed = |end| {
        raw.strip_suffix(end)
            .is_some_and(|s| !s.is_empty() && !escaped(s))
    };
    match token {
        Token::Comment(text) if raw.len() == text.len() + 2 => out.push_str("*/"),
        Token::QuotedString(_) => {
            let quote = char::from(raw.as_bytes()[0]);
            if !closed(quote) {
                // CSS Syntax 3 §4.3.5 discards a final backslash in a string.
                if escaped(raw) {
                    out.pop();
                }
                out.push(quote);
            }
        }
        Token::UnquotedUrl(_) | Token::BadUrl(_) if !closed(')') => {
            if escaped(raw) {
                out.push('\u{fffd}');
            }
            out.push(')');
        }
        // CSS Syntax 3 §4.3.7 consumes an escaped EOF as U+FFFD.
        _ if escaped(raw) => out.push('\u{fffd}'),
        _ => {}
    }
}
