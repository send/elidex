//! CSS Lists 3 §4 counter names and §§4.1–4.2 property lists.
use cssparser::{Delimiter, ParseError, Parser};
use elidex_plugin::{is_excluded_custom_ident, CounterResetEntry, CssValue};

use super::{single_decl, Declaration};

#[derive(Clone, Copy)]
pub(super) enum NameUse {
    Property,
    Content,
}

pub(super) fn parse_counter_name<'i>(
    input: &mut Parser<'i, '_>,
    usage: NameUse,
) -> Result<String, ParseError<'i, ()>> {
    let name = input.expect_ident_cloned()?;
    let is = |word: &str| name.eq_ignore_ascii_case(word);
    // #11-list-counter-baking-ua-rule-and-hints: until LC-2 removes the
    // content winner dependency (N-1), preserve these names in §4.7.
    let keep_content = matches!(usage, NameUse::Content)
        && [
            "none",
            "default",
            "initial",
            "inherit",
            "unset",
            "revert",
            "revert-layer",
            "revert-rule",
        ]
        .into_iter()
        .any(is);
    // #11-css-wide-revert-keyword: LC-1p2 removes the two exceptions.
    if !keep_content
        && !is("revert-layer")
        && !is("revert-rule")
        && (is("none") || is_excluded_custom_ident(&name))
    {
        return Err(input.new_custom_error(()));
    }
    Ok(name.to_string())
}

fn entries<'i, T>(
    input: &mut Parser<'i, '_>,
    property: &str,
    mut entry: impl FnMut(&mut Parser<'i, '_>) -> Result<T, ParseError<'i, ()>>,
    value: impl FnOnce(Vec<T>) -> CssValue,
) -> Vec<Declaration> {
    input
        .parse_until_before(Delimiter::Bang | Delimiter::Semicolon, |list| {
            let mut items = Vec::new();
            if list.try_parse(|p| p.expect_ident_matching("none")).is_err() {
                items.push(entry(list)?);
                while !list.is_exhausted() {
                    items.push(entry(list)?);
                }
            }
            Ok::<_, ParseError<'i, ()>>(single_decl(property, value(items)))
        })
        .unwrap_or_default()
}

pub(super) fn parse_counter_reset(input: &mut Parser) -> Vec<Declaration> {
    entries(
        input,
        "counter-reset",
        |p| {
            if p.try_parse(|p| p.expect_function_matching("reversed"))
                .is_ok()
            {
                let name =
                    p.parse_nested_block(|block| parse_counter_name(block, NameUse::Property))?;
                return Ok(match p.try_parse(Parser::expect_integer) {
                    Ok(n) => CounterResetEntry::reversed(name, n),
                    Err(_) => CounterResetEntry::reversed_without_start(name),
                });
            }
            let name = parse_counter_name(p, NameUse::Property)?;
            Ok(CounterResetEntry::new(
                name,
                p.try_parse(Parser::expect_integer).unwrap_or(0),
            ))
        },
        CssValue::CounterReset,
    )
}

pub(super) fn parse_counter_increment(input: &mut Parser) -> Vec<Declaration> {
    entries(
        input,
        "counter-increment",
        |p| {
            Ok((
                parse_counter_name(p, NameUse::Property)?,
                p.try_parse(Parser::expect_integer).unwrap_or(1),
            ))
        },
        CssValue::CounterIncrement,
    )
}

pub(super) fn parse_counter_set(input: &mut Parser) -> Vec<Declaration> {
    entries(
        input,
        "counter-set",
        |p| {
            Ok((
                parse_counter_name(p, NameUse::Property)?,
                p.try_parse(Parser::expect_integer).unwrap_or(0),
            ))
        },
        CssValue::CounterSet,
    )
}
