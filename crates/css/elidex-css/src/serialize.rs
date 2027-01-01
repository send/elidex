//! Stylesheet → CSS-text serialisation for CSSOM `CSSStyleSheet` mutators.
//!
//! When `CSSStyleSheet.insertRule` / `deleteRule` mutate the rule list, the
//! result must be visible to the cascade — which re-parses `<style>.textContent`
//! on every walk. This module converts a [`Stylesheet`] back to a CSS text
//! string suitable for writing through `node.textContent` (the canonical
//! `EcsDom`-versioned write path).
//!
//! The serialisation is **source-text concatenation**, not AST round-trip:
//! each [`CssRule`](crate::parser::CssRule) carries a `source_text` captured at parse time for
//! preservation of author syntax across unrelated edits. The captured
//! text is the post-parse normalised form (the parser builds
//! `format!("{selector_text} {{ {body_text} }}")` over the trimmed
//! prelude + body slices), so a `<style>{div{color:red}}` round-trip
//! through `insertRule` becomes `div { color:red }` with whitespace
//! around the braces. Author-visible CSS semantics are preserved; only
//! exact byte-equivalence with the original textContent is not.

use crate::{groups::Child, parser::Stylesheet};

/// CSS Conditional 3 §2. Walk the original tree, including inactive and empty
/// groups. Each leaf addresses its current source-order slot.
#[must_use]
pub fn serialize_stylesheet(sheet: &Stylesheet) -> String {
    fn emit(sheet: &Stylesheet, children: &[Child], out: &mut String) {
        for (i, child) in children.iter().enumerate() {
            if i != 0 {
                out.push('\n');
            }
            match *child {
                Child::Style(i) => out.push_str(&sheet.rules[i].source_text),
                Child::Page(i) => out.push_str(&sheet.page_rules[i].source),
                Child::Keyframes(i) => out.push_str(&sheet.keyframes_raw[i].source),
                Child::Group(id) => {
                    let group = sheet.tree.group(id);
                    out.push_str(&group.header);
                    emit(sheet, &group.children, out);
                    out.push('}');
                }
            }
        }
    }
    let mut out = String::new();
    emit(sheet, &sheet.tree.roots, &mut out);
    out
}

impl crate::CssRule {
    /// CSSOM §6.4.3. Internal UA namespace guards have no author syntax.
    #[must_use]
    pub fn serialized_selector(&self) -> Option<String> {
        crate::selector::serialize_group(&self.selectors)
    }

    /// CSSOM §6.4.3 selectorText setter, steps 1–3. Replace only the
    /// prelude. An invalid group or an identical list leaves source intact.
    pub(crate) fn set_selector_text(&mut self, text: &str) -> bool {
        let Ok(selectors) = crate::parse_selector_from_str(text) else {
            return false;
        };
        if self.selectors == selectors {
            return false;
        }
        let selector_text = crate::selector::serialize_group(&selectors)
            .expect("author selectors have no UA namespace guards");
        let body = self
            .source_text
            .strip_prefix(&self.selector_text)
            .expect("the captured prelude starts the rule source");
        self.source_text = format!("{selector_text}{body}");
        self.selector_text = selector_text;
        self.selectors = selectors;
        true
    }

    /// CSSOM §6.4, serialize a CSS style rule, step 1. Preserve the
    /// standalone declaration body until declaration serialization is shared.
    #[must_use]
    pub fn standalone_css_text(&self) -> Option<String> {
        let mut text = self.serialized_selector()?;
        text.push_str(self.source_text.strip_prefix(&self.selector_text)?);
        Some(text)
    }
}

impl Stylesheet {
    /// CSSOM §6.4 public rule serialization. The CSSOM caller supplies its
    /// declaration-block serializer. Owner write-back retains all original leaves.
    pub fn rule_css_text(
        &self,
        rule_id: u64,
        declarations: impl Fn(&crate::CssRule) -> String,
    ) -> Option<String> {
        let child = if let Some(group) = self.tree.group_id(rule_id) {
            Child::Group(group)
        } else {
            Child::Style(self.rules.iter().position(|rule| rule.rule_id == rule_id)?)
        };
        self.public_text(child, &declarations)
    }

    fn public_text(
        &self,
        child: Child,
        declarations: &impl Fn(&crate::CssRule) -> String,
    ) -> Option<String> {
        use crate::groups::Condition;
        match child {
            Child::Page(_) | Child::Keyframes(_) => None,
            Child::Style(i) => {
                let rule = &self.rules[i];
                let mut out = format!("{} {{ ", rule.serialized_selector()?);
                let body = declarations(rule);
                if !body.is_empty() {
                    out.push_str(&body);
                    out.push(' ');
                }
                out.push('}');
                Some(out)
            }
            Child::Group(id) => {
                let group = self.tree.group(id);
                let header = match &group.condition {
                    Condition::Media(list) => format!("@media {list}"),
                    Condition::Supports { text, .. } => format!("@supports {text}"),
                };
                let children = group
                    .children
                    .iter()
                    .filter_map(|child| self.public_text(*child, declarations))
                    .map(|s| format!("  {}", s.replace('\n', "\n  ")))
                    .collect::<Vec<_>>()
                    .join("\n");
                Some(format!("{header} {{\n{children}\n}}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_stylesheet;
    use crate::Origin;

    #[test]
    fn selector_serialization_keeps_escaped_tab_on_owner_writeback() {
        let mut sheet = parse_stylesheet(".a\\\t{} b{}", Origin::Author);
        let original = sheet.rules[0].selectors.clone();
        sheet.insert_rule_at(None, 1, "p{}", &mut 100).unwrap();
        let again = parse_stylesheet(&serialize_stylesheet(&sheet), Origin::Author);
        assert_eq!(again.rules.len(), 3);
        assert_eq!(again.rules[0].selectors, original);
    }

    #[test]
    fn roundtrip_single_rule() {
        let ss = parse_stylesheet("div { color: red; }", Origin::Author);
        let text = serialize_stylesheet(&ss);
        // Re-parse and ensure structure preserved.
        let again = parse_stylesheet(&text, Origin::Author);
        assert_eq!(again.rules.len(), 1);
        assert_eq!(again.rules[0].declarations[0].property, "color");
    }

    #[test]
    fn roundtrip_multi_rule_preserves_order() {
        let ss = parse_stylesheet(
            "div { color: red; } p { color: blue; } span { display: none; }",
            Origin::Author,
        );
        let text = serialize_stylesheet(&ss);
        let again = parse_stylesheet(&text, Origin::Author);
        assert_eq!(again.rules.len(), 3);
        assert_eq!(again.rules[0].declarations[0].property, "color");
        assert_eq!(again.rules[2].declarations[0].property, "display");
    }

    #[test]
    fn empty_sheet_produces_empty_text() {
        let ss = parse_stylesheet("", Origin::Author);
        assert_eq!(serialize_stylesheet(&ss), "");
    }

    #[test]
    fn media_wrapper_survives_roundtrip() {
        // Regression guard: a CSSOM mutation round-trip must NOT unwrap `@media`
        // into an unconditional rule (CSS Conditional §2). After
        // parse → serialize → re-parse, the inner rule keeps its condition.
        let ss = parse_stylesheet(
            "@media screen { div { color: red; } } p { color: blue; }",
            Origin::Author,
        );
        let text = serialize_stylesheet(&ss);
        assert!(text.contains("@media"), "wrapper reconstructed: {text}");
        let again = parse_stylesheet(&text, Origin::Author);
        assert_eq!(again.rules.len(), 2);
        // The `div` rule is still gated; `p` is still unconditional.
        let div = again
            .rules
            .iter()
            .find(|r| r.selector_text == "div")
            .unwrap();
        let p = again.rules.iter().find(|r| r.selector_text == "p").unwrap();
        assert_eq!(again.tree.depth(div.parent), 1);
        assert!(p.parent.is_none());
    }

    #[test]
    fn supports_preserves_inactive_siblings_and_side_rules() {
        let css = "a{} @supports (unknown: x) {b{} @media print {@page {size:A4} @keyframes x {to{opacity:1}}} c{}}
                   @supports (display: grid) {} d{}";
        let mut counter = 0;
        let mut sheet = crate::parser::parse_sheet(css, Origin::Author, None, &mut counter);
        let rule = crate::parse_single_rule("e{}").unwrap();
        sheet.insert_style(3, rule, &mut counter);
        let detached = sheet.remove_style(0);
        assert_eq!(serialize_stylesheet(&detached), "a { }");
        let text = serialize_stylesheet(&sheet);
        assert_eq!(text.matches("@supports").count(), 2);
        let again = parse_stylesheet(&text, Origin::Author);
        assert_eq!(
            again
                .rules
                .iter()
                .map(|r| r.selector_text.as_str())
                .collect::<Vec<_>>(),
            ["b", "c", "e", "d"]
        );
        assert_eq!(again.rules[0].parent, again.rules[1].parent);
        let env = crate::media::MediaEnvironment {
            medium: crate::media::Medium::Print,
            ..Default::default()
        };
        assert!(!again.tree.active(again.rules[0].parent, &env));
        assert!(!again.tree.active(again.keyframes_raw[0].parent, &env));
        assert!(!again.tree.active(again.page_rules[0].parent, &env));
        assert!(again.rules[2].parent.is_none());
    }

    #[test]
    fn nested_media_wrapper_survives_roundtrip() {
        let ss = parse_stylesheet(
            "@media screen { @media (min-width: 1px) { x { top: 0; } } }",
            Origin::Author,
        );
        let again = parse_stylesheet(&serialize_stylesheet(&ss), Origin::Author);
        assert_eq!(again.rules.len(), 1);
        assert_eq!(again.tree.depth(again.rules[0].parent), 2);
    }
}
