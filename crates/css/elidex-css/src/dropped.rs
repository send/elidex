//! Counts what a style sheet loses, by name only. For measurement.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use elidex_plugin::tally::count;
use elidex_plugin::CssPropertyRegistry;

use crate::selector::parse_selector_from_str;

/// A selector of a rule that was dropped whole, without the pseudo-classes
/// that the parser refuses.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DroppedRule {
    pub selector: String,
    /// The pseudo-classes removed from the rule, the at-rule, or `other`.
    pub kind: String,
    /// The names of the declarations of its body.
    pub names: Vec<String>,
}

const MOST_KEPT: usize = 20_000;
const DEEPEST_KEPT: usize = 32;

static KEPT: Mutex<BTreeSet<DroppedRule>> = Mutex::new(BTreeSet::new());

thread_local! {
    static QUIET: Cell<bool> = const { Cell::new(false) };
}

/// The dropped rules kept so far.
#[must_use]
pub fn dropped_rules() -> Vec<DroppedRule> {
    let kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    kept.iter().cloned().collect()
}

/// Parse again without counting anything.
pub fn quietly<T>(parse: impl FnOnce() -> T) -> T {
    let before = QUIET.replace(true);
    let made = parse();
    QUIET.set(before);
    made
}

/// The names of the declarations of a block of which the parser makes nothing.
#[must_use]
pub fn lost_names(block: &str, registry: Option<&CssPropertyRegistry>) -> Vec<String> {
    let mut names = Vec::new();
    for item in items(block, usize::MAX) {
        let Some(name) = declared(item.0) else {
            continue;
        };
        if item.1.is_none()
            && quietly(|| {
                crate::declaration::parse_declaration_block_with_registry(item.0, registry)
            })
            .is_empty()
        {
            names.push(name);
        }
    }
    names
}

/// The items of a block or a rule list: what stands before `;` or a block, and
/// the inner text of the block.
fn items(text: &str, most: usize) -> Vec<(&str, Option<&str>)> {
    let bytes = text.as_bytes();
    let (mut found, mut start, mut open, mut depth, mut braces) = (Vec::new(), 0, 0, 0_i32, 0_i32);
    let (mut at, mut quote) = (0, None);
    while at < bytes.len() && found.len() < most {
        let byte = bytes[at];
        match (quote, byte) {
            (_, b'\\') => at += 1,
            (Some(end), _) if byte == end => quote = None,
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'/') if bytes.get(at + 1) == Some(&b'*') => {
                at = text[at + 2..]
                    .find("*/")
                    .map_or(bytes.len(), |end| at + 3 + end);
            }
            (None, b'(' | b'[') => depth += 1,
            (None, b')' | b']') => depth -= 1,
            (None, b'{') => {
                if braces == 0 {
                    open = at;
                }
                braces += 1;
            }
            (None, b'}') if braces > 0 => {
                braces -= 1;
                if braces == 0 {
                    found.push((&text[start..open], Some(&text[open + 1..at])));
                    start = at + 1;
                }
            }
            (None, b';') if depth <= 0 && braces == 0 => {
                found.push((&text[start..at], None));
                start = at + 1;
            }
            _ => {}
        }
        at += 1;
    }
    if found.len() >= most {
        return found;
    }
    if braces > 0 {
        found.push((&text[start..open], Some(&text[open + 1..])));
    } else if start < text.len() {
        found.push((&text[start..], None));
    }
    found
}

fn without_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("/*") {
        out.push_str(&rest[..at]);
        rest = rest[at + 2..]
            .find("*/")
            .map_or("", |end| &rest[at + 4 + end..]);
    }
    out.push_str(rest);
    out.trim().to_owned()
}

/// A name that may be printed: letters and `-` only.
fn plain(name: &str) -> String {
    let plain = !name.is_empty()
        && name.len() <= 40
        && name.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-');
    if plain {
        name.to_ascii_lowercase()
    } else {
        "?".to_owned()
    }
}

/// The property name of a declaration.
fn declared(item: &str) -> Option<String> {
    let item = without_comments(item);
    let (name, _) = item.split_once(':')?;
    let name = name.trim_end();
    if name.starts_with("--") {
        Some("--*".to_owned())
    } else if !name.is_empty() && ident(name) == name {
        Some(plain(name))
    } else {
        None
    }
}

/// The selector without what the parser refuses, and the names of that. `None`
/// when it has an unknown pseudo-element, or nothing is left.
fn stripped(selector: &str) -> Option<(String, Vec<String>)> {
    let bytes = selector.as_bytes();
    let (mut out, mut kinds) = (String::new(), Vec::new());
    let (mut from, mut at, mut depth, mut quote) = (0, 0, 0_i32, None);
    while at < bytes.len() {
        let byte = bytes[at];
        match (quote, byte) {
            (_, b'\\') => at += 1,
            (Some(end), _) if byte == end => quote = None,
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'(' | b'[') => depth += 1,
            (None, b')' | b']') => depth -= 1,
            (None, b':') if depth == 0 => {
                let element = bytes.get(at + 1) == Some(&b':');
                let name_at = at + if element { 2 } else { 1 };
                let name = ident(&selector[name_at..]);
                let mut end = name_at + name.len();
                let function = bytes.get(end) == Some(&b'(');
                if function {
                    end += closing(&selector[end..]);
                }
                if parse_selector_from_str(&selector[at..end]).is_err() {
                    if element {
                        return None;
                    }
                    let call = if function { "()" } else { "" };
                    kinds.push(format!(":{}{call}", plain(name)));
                    out.push_str(&selector[from..at]);
                    // A compound left with nothing stands for any element.
                    let bare = |c: char| c.is_whitespace() || ">+~".contains(c);
                    if out.chars().next_back().is_none_or(bare)
                        && selector[end..].chars().next().is_none_or(bare)
                    {
                        out.push('*');
                    }
                    from = end;
                }
                at = end.max(at + 1);
                continue;
            }
            _ => {}
        }
        at += 1;
    }
    out.push_str(selector.get(from..).unwrap_or_default());
    let out = out.trim().to_owned();
    (!out.is_empty() && out != "*" || selector.trim() == "*").then_some((out, kinds))
}

/// The length of the bracketed text that `text` starts with.
fn closing(text: &str) -> usize {
    let (mut depth, mut quote, mut escaped) = (0_i32, None, false);
    for (at, c) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match (quote, c) {
            (_, '\\') => escaped = true,
            (Some(end), _) if c == end => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => {
                depth -= 1;
                if depth == 0 {
                    return at + 1;
                }
            }
            _ => {}
        }
    }
    text.len()
}

/// Keep the selectors of one dropped rule with a declaration block.
fn keep(prelude: &str, body: &str, at_rule: Option<&str>) {
    let mut names: Vec<String> = items(body, usize::MAX)
        .into_iter()
        .filter(|item| item.1.is_none())
        .filter_map(|item| declared(item.0))
        .collect();
    names.sort();
    names.dedup();
    let prelude = without_comments(prelude);
    let selectors: Vec<_> = split(&prelude)
        .into_iter()
        .filter_map(|selector| stripped(selector.trim()))
        .collect();
    let mut kinds: Vec<&String> = selectors.iter().flat_map(|s| &s.1).collect();
    kinds.sort();
    kinds.dedup();
    let kind = match at_rule {
        Some(name) => format!("@{name}"),
        None if kinds.is_empty() => "other".to_owned(),
        None => kinds
            .iter()
            .map(|k| k.as_str())
            .collect::<Vec<_>>()
            .join("+"),
    };
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    for (selector, _) in &selectors {
        if kept.len() >= MOST_KEPT {
            return;
        }
        kept.insert(DroppedRule {
            selector: selector.clone(),
            kind: kind.clone(),
            names: names.clone(),
        });
    }
}

/// Keep the rules inside the rule list of a dropped at-rule.
fn keep_inside(list: &str, at_rule: &str, depth: usize) {
    for (prelude, block) in items(list, usize::MAX) {
        let Some(block) = block else {
            continue;
        };
        if !without_comments(prelude).starts_with('@') {
            keep(prelude, block, Some(at_rule));
        } else if depth < DEEPEST_KEPT {
            keep_inside(block, at_rule, depth + 1);
        }
    }
}

fn ident(text: &str) -> &str {
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .unwrap_or(text.len());
    &text[..end]
}

/// A rule of a rule list that was dropped, from its first character on. `source`
/// can end at the brace that opens its block; `css` is the text it is a part of.
pub(crate) fn rule(source: &str, css: &str) {
    if QUIET.get() {
        return;
    }
    let at = (source.as_ptr() as usize).checked_sub(css.as_ptr() as usize);
    let whole = at.and_then(|at| css.get(at..)).unwrap_or(source);
    let first = items(whole, 1).first().copied();
    if let Some(name) = source.strip_prefix('@') {
        count("at-rule", &ident(name).to_ascii_lowercase());
        if let Some((_, Some(block))) = first {
            keep_inside(block, &plain(ident(name)), 0);
        }
        return;
    }
    if let Some((prelude, Some(block))) = first {
        keep(prelude, block, None);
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
    if QUIET.get() {
        return;
    }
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
    if QUIET.get() {
        return;
    }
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
