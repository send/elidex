use cssparser::Parser;
use elidex_plugin::CssValue;

/// Read one quoted family or up to `word_limit` consecutive identifiers
/// (CSS Fonts §2.1.1). Leave unsupported input for the caller's recovery.
pub fn read_font_family_item(input: &mut Parser<'_, '_>, word_limit: usize) -> Option<CssValue> {
    if let Ok(s) = input.try_parse(Parser::expect_string_cloned) {
        return Some(CssValue::String(s.to_string()));
    }
    if word_limit == 0 {
        return None;
    }
    let mut name = input
        .try_parse(Parser::expect_ident_cloned)
        .ok()?
        .to_string();
    for _ in 1..word_limit {
        let Ok(word) = input.try_parse(Parser::expect_ident_cloned) else {
            break;
        };
        name.push(' ');
        name.push_str(&word);
    }
    Some(CssValue::Keyword(name))
}
