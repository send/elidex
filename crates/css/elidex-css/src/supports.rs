//! CSS Conditional 3 §6. Invalid conditions and valid false terms are distinct.
use crate::{parser::DeclarationListParser, selector::parse::supports_selector};
use cssparser::{ParseError, Parser, ParserInput, Token};
use elidex_plugin::CssPropertyRegistry;

type Registry<'a> = Option<&'a CssPropertyRegistry>;

/// CSS Conditional 3 §7.5. The single-argument overload also accepts the
/// contents of one supports-decl without its enclosing parentheses.
#[must_use]
pub fn supports_condition(text: &str, registry: Registry<'_>) -> bool {
    let mut source = ParserInput::new(text);
    let input = &mut Parser::new(&mut source);
    if !valid_tokens(input) {
        return false;
    }
    input
        .try_parse(|p| condition(p, registry))
        .unwrap_or_else(|()| declaration(input, registry))
}

/// Parse a stylesheet prelude, where parentheses cannot be omitted.
pub(crate) fn prelude(input: &mut Parser, registry: Registry<'_>) -> Result<bool, ()> {
    if !valid_tokens(input) {
        return Err(());
    }
    condition(input, registry)
}

// Validate even unknown functions before treating them as general-enclosed.
// Reject the whole query on a resource limit, including beneath negation.
fn valid_tokens(input: &mut Parser) -> bool {
    fn scan<'i>(input: &mut Parser<'i, '_>, depth: u8) -> Result<(), ParseError<'i, ()>> {
        while let Ok(token) = input.next_including_whitespace_and_comments() {
            match token {
                Token::Function(_)
                | Token::ParenthesisBlock
                | Token::SquareBracketBlock
                | Token::CurlyBracketBlock => {
                    if depth >= 32 {
                        return Err(input.new_custom_error(()));
                    }
                    input.parse_nested_block(|block| scan(block, depth + 1))?;
                }
                token if token.is_parse_error() => return Err(input.new_custom_error(())),
                _ => {}
            }
        }
        Ok(())
    }
    let start = input.state();
    let valid = scan(input, 0).is_ok();
    input.reset(&start);
    valid
}

fn declaration(input: &mut Parser, registry: Registry<'_>) -> bool {
    cssparser::parse_one_declaration(
        input,
        &mut DeclarationListParser {
            registry,
            in_page: false,
        },
    )
    .is_ok()
}

fn condition(input: &mut Parser, registry: Registry<'_>) -> Result<bool, ()> {
    if input.try_parse(|p| p.expect_ident_matching("not")).is_ok() {
        let result = term(input, registry)?;
        input.expect_exhausted().map_err(|_| ())?;
        return Ok(!result);
    }
    let mut result = term(input, registry)?;
    let mut operator = None;
    while !input.is_exhausted() {
        let name = input.expect_ident().map_err(|_| ())?;
        let and = name.eq_ignore_ascii_case("and");
        if !and && !name.eq_ignore_ascii_case("or") || operator.is_some_and(|op| op != and) {
            return Err(());
        }
        operator = Some(and);
        let next = term(input, registry)?;
        result = if and { result && next } else { result || next };
    }
    Ok(result)
}

fn term(input: &mut Parser, registry: Registry<'_>) -> Result<bool, ()> {
    let selector = match input.next().map_err(|_| ())? {
        Token::ParenthesisBlock => false,
        Token::Function(name) if name.eq_ignore_ascii_case("selector") => true,
        Token::Function(_) => return Ok(false),
        _ => return Err(()),
    };
    input
        .parse_nested_block(|block| {
            let matched = if selector {
                supports_selector(block)
            } else {
                block
                    .try_parse(|p| condition(p, registry))
                    .unwrap_or_else(|()| declaration(block, registry))
            };
            // A syntactically valid but unrecognized block is general-enclosed.
            while block.next_including_whitespace_and_comments().is_ok() {}
            Ok::<_, ParseError<'_, ()>>(matched)
        })
        .map_err(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn condition_grammar() {
        for text in [
            "display:flex",
            "display:flex !important",
            "not selector(:where(:is(.ok,:unknown)))",
            "(display:grid) or future(1,2)",
            "(display:grid)/**/and/**/(color:red)",
            "(display:flex !important)",
            "(--MyVar: 7)",
            "(color:var(--x))",
            "not future(a)",
            "(unknown:x) or ((display:grid) and (display:block))",
            "selector(div:is(.a, :where(#b)))",
            "not (unicode-bidi:isolate)",
        ] {
            assert!(supports_condition(text, None), "{text}");
        }
        for text in [
            "",
            "not (display:flex) and (display:block)",
            "(display:flex) or junk",
            "(unknown:x) and (display:flex) or (display:block)",
            "(display:block) trailing",
            "(display:block) or (color:red) junk",
            "selector(:nth-child(2 of :is(div,:unknown)))",
            "selector(:where())",
            "(--x:1; color:red)",
            "display:grid; color:red",
            "(display:grid !bad)",
            "selector(div,p)",
            "selector(:is(div,:where(p,:unknown)))",
            "not future(x])",
            "(display:block) or (color:red) and (display:flex)",
        ] {
            assert!(!supports_condition(text, None), "{text}");
        }
        for depth in [32, 33, 1000] {
            let text = format!("{}display:block{}", "(".repeat(depth), ")".repeat(depth));
            assert_eq!(supports_condition(&text, None), depth == 32);
        }
    }
}
