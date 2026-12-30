//! Counts what a style sheet loses, by name only. For measurement.

use elidex_plugin::tally::count;
use elidex_plugin::CssPropertyRegistry;

use crate::selector::parse_selector_from_str;

fn ident(text: &str) -> &str {
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .unwrap_or(text.len());
    &text[..end]
}

/// A rule of a rule list that was dropped, from its first character on.
pub(crate) fn rule(source: &str) {
    if let Some(name) = source.strip_prefix('@') {
        count("at-rule", &ident(name).to_ascii_lowercase());
        return;
    }
    count("rule", "all");
    let prelude = source.split('{').next().unwrap_or_default();
    for selector in split(prelude) {
        if parse_selector_from_str(selector).is_err() {
            names(selector);
        }
    }
}

/// An item of a style rule's block that was dropped.
pub(crate) fn body(source: &str, registry: Option<&CssPropertyRegistry>) {
    if let Some(name) = source.strip_prefix('@') {
        count("nested-at-rule", &ident(name).to_ascii_lowercase());
        return;
    }
    let name = ident(source);
    let rest = source[name.len()..].trim_start();
    if name.is_empty() && !source.starts_with('*') || source.contains('{') {
        count("nested-rule", "all");
    } else if rest.starts_with(':') {
        declaration(name, registry);
    } else {
        count("not-a-declaration", "all");
    }
}

pub(crate) fn declaration(name: &str, registry: Option<&CssPropertyRegistry>) {
    let name = name.to_ascii_lowercase();
    if name.starts_with("--") {
        count("value", "--*");
    } else if crate::declaration::declaration_members(&name, registry).is_empty() {
        count("property", &name);
    } else {
        count("value", &name);
    }
}

/// Split at the commas outside brackets.
fn split(prelude: &str) -> Vec<&str> {
    let (mut depth, mut start, mut parts) = (0_i32, 0, Vec::new());
    for (at, c) in prelude.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&prelude[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&prelude[start..]);
    parts
}

/// The pseudo-classes and pseudo-elements that the parser does not know. When
/// it knows every plain one, the functional ones; else the rest.
fn names(selector: &str) {
    let (mut unknown, mut functions) = (Vec::new(), Vec::new());
    let mut rest = selector;
    while let Some(at) = rest.find(':') {
        let colons = if rest[at..].starts_with("::") { 2 } else { 1 };
        let name = ident(&rest[at + colons..]);
        let whole = &rest[at..at + colons + name.len()];
        rest = &rest[at + colons + name.len()..];
        if rest.starts_with('(') {
            functions.push(format!("{whole}()"));
        } else if !name.is_empty() && parse_selector_from_str(whole).is_err() {
            unknown.push(whole.to_owned());
        }
    }
    let found = if unknown.is_empty() {
        functions
    } else {
        unknown
    };
    if found.is_empty() {
        count("selector", "other");
    }
    for name in found {
        count("selector", &name.to_ascii_lowercase());
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dropped_parts_are_written() {
        let css = "@layer a { p { color: red } } @font-face { src: url(x) } \
            p:focus-visible, a:hover, li:has(> p) { color: red } p::selection { color: red } \
            p { zoom: 1; color: nocolor; display: block; a:hover { color: red } } \
            p { &:hover { color: red } } p { @media all { color: red } } \
            @media all { @container (width > 1px) { p { color: red } } b:nope { color: red } } \
            p > > b { color: red }";
        let _ = crate::parse_stylesheet(css, crate::Origin::Author);
        let _ = crate::declaration::parse_declaration_block("zoom: 1; width: red; color: red");
        std::thread::sleep(std::time::Duration::from_secs(6));
    }
}
