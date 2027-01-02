//! CSS stylesheet parser.
//!
//! Uses the `cssparser` crate for tokenization and rule-level parsing,
//! delegating property value parsing to [`crate::declaration`].

use cssparser::{
    AtRuleParser, CowRcStr, DeclarationParser, ParseError, Parser, ParserInput, ParserState,
    QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser, StyleSheetParser,
};

use elidex_plugin::{css_serialization::complete_body, CssPropertyRegistry};

use crate::declaration::{parse_property_value, Declaration, Origin};
use crate::groups::{AtRule, Child, Condition, GroupId, RuleTree};
use crate::media::parse_media_query_list;
use crate::page::{self, PageAlternative, PageRule};
use crate::rules::Rules;
use crate::selector::{parse_selector_list, Selector};

/// Maximum combined `@media` and `@supports` nesting depth before a
/// deeper block is dropped via CSS error recovery. This bounds the recursion
/// in [`RuleListParser`]'s at-rule handling — a DoS guard for untrusted CSS
/// (`@media{@media{@media …}}`). It is a **distinct** concern from
/// `media::MAX_MEDIA_NESTING_DEPTH` (which bounds `( … )` depth *inside* one
/// media query); this caps the depth of *rule* grouping.
const MAX_AT_RULE_NESTING_DEPTH: usize = 32;

/// A parsed CSS stylesheet.
#[derive(Clone, Debug, Default)]
pub struct Stylesheet {
    /// Grammar used to admit declarations (CSS Cascade §5). A missing registry
    /// selects the built-in-only parser when reparsing a substituted value.
    pub grammar_registry: Option<std::sync::Arc<CssPropertyRegistry>>,
    /// CSS Values 4 §4.5.4: final location of a linked sheet, if attached.
    pub location: Option<std::sync::Arc<crate::SheetLocation>>,
    /// The cascade origin of this stylesheet.
    pub origin: Origin,
    pub(crate) rules: Rules,
    /// Ordered roots and conditional groups for CSSOM and leaf activation.
    pub tree: RuleTree,
    /// Raw `@keyframes` blocks: `(name, body_text)`.
    ///
    /// Extracted during parsing. The body text is the content between
    /// the outer `{ }` braces and must be parsed by the animation handler
    /// (e.g. `elidex_css_anim::parse::parse_keyframes`).
    pub keyframes_raw: Vec<AtRule<(String, String)>>,
    /// Parsed `@page` rules (CSS Paged Media Level 3).
    pub page_rules: Vec<AtRule<PageRule>>,
}

/// A single CSS rule (selector list + declarations).
#[derive(Clone, Debug)]
pub struct CssRule {
    /// Selectors for this rule.
    pub selectors: Vec<Selector>,
    /// Declarations (all longhand, shorthands already expanded).
    pub declarations: Vec<Declaration>,
    /// Position in the source stylesheet (0-based).
    pub source_order: u32,
    /// Stable opaque identity for CSSOM rule wrappers (`CSSStyleRule`,
    /// `CSSMediaRule`, …). Issued sequentially at parse time and at
    /// `insertRule` time from the caller’s rule ID counter; survives
    /// `deleteRule` reordering so a JS reference like
    /// `let r = sheet.cssRules[1]; sheet.deleteRule(0); r.cssText`
    /// continues to address the right rule.
    pub rule_id: u64,
    /// Owner write-back retains the parsed source, including branches
    /// discarded by forgiving selector-list parsing.
    pub source_text: String,
    /// Original prelude prefix of [`Self::source_text`]. Its length locates
    /// the body even if an attribute string contains an opening brace.
    pub selector_text: String,
    /// Innermost conditional group in the owning stylesheet.
    pub parent: Option<GroupId>,
}

#[cfg(any(test, feature = "fixtures"))]
/// Parse a test fixture using only built-in properties.
///
/// Invalid rules are silently skipped per CSS error recovery rules.
/// `@keyframes` rules are extracted into [`Stylesheet::keyframes_raw`].
#[must_use]
pub fn parse_stylesheet(css: &str, origin: Origin) -> Stylesheet {
    parse_sheet(css, origin, None, &mut 0)
}

/// Parse one qualified rule for `CSSStyleSheet.insertRule`. CSSOM §6.1.2
/// steps 3–4 parse a rule and throw `SyntaxError` for a syntax error.
/// This helper also returns `None` for at-rules it does not support.
///
/// The returned rule has `rule_id = 0` and `source_order = 0`. The
/// caller assigns the stable ID through [`Stylesheet::insert_style`]. The
/// edited sheet is serialized and reparsed before the next cascade.
#[must_use]
pub fn parse_single_rule(css: &str) -> Option<CssRule> {
    parse_single_rule_with_registry(css, None)
}

/// Parse an inserted rule using its owning stylesheet's declaration grammar.
#[must_use]
pub fn parse_single_rule_with_registry(
    css: &str,
    registry: Option<&CssPropertyRegistry>,
) -> Option<CssRule> {
    let sheet = parse_one(css, registry, &mut 0, 0)?;
    match sheet.tree.roots.as_slice() {
        [Child::Style(_)] => sheet.rules.into_first(),
        _ => None,
    }
}

pub(crate) fn parse_one(
    css: &str,
    registry: Option<&CssPropertyRegistry>,
    next_rule_id: &mut u64,
    depth: usize,
) -> Option<Stylesheet> {
    // CSS Syntax 3 §4.2 and §5.4.6. Let the tokenizer skip CSS whitespace.
    // A non-ASCII space can be part of an identifier or a trailing token.
    let css = crate::trim_css(css);
    let mut pi = ParserInput::new(css);
    let mut input = Parser::new(&mut pi);
    let mut sheet = Stylesheet::default();
    let mut parser = RuleListParser {
        next_rule_id,
        nesting: depth,
        overflow: false,
        source_len: css.len(),
        css,
        sheet: &mut sheet,
        registry,
        stack: Vec::new(),
    };
    cssparser::parse_one_rule(&mut input, &mut parser).ok()?;
    (!parser.overflow).then_some(sheet)
}

/// Parse a CSS string into a [`Stylesheet`], with an explicit handler registry.
///
/// Properties not handled by the built-in parser
/// (e.g. `transition-*`, `animation-*`) are dispatched to the matching
/// [`CssPropertyHandler`](elidex_plugin::CssPropertyHandler) for parsing.
///
/// `@keyframes` rules are always extracted into [`Stylesheet::keyframes_raw`].
#[must_use]
pub fn parse_stylesheet_with_registry(
    css: &str,
    origin: Origin,
    registry: &CssPropertyRegistry,
) -> Stylesheet {
    Stylesheet::parse_with_ids(css, origin, registry, &mut 0)
}

/// Parse built-in HTML UA rules consisting of simple compounds joined
/// only by child combinators. HTML §15.3 defaults exclude foreign names.
#[must_use]
pub fn parse_html_ua_stylesheet(css: &str, registry: &CssPropertyRegistry) -> Stylesheet {
    let mut next_rule_id = 0;
    let mut sheet = Stylesheet::empty(Origin::UserAgent);
    let html = parse_stylesheet_with_registry(css, Origin::UserAgent, registry);
    for mut rule in html.rules().iter().cloned() {
        rule.source_order = u32::try_from(sheet.rules().len()).expect("bounded UA sheet");
        for selector in &mut rule.selectors {
            use crate::SelectorComponent::{Child, HtmlNamespace};
            // Each compound in these HTML rules is joined by a child combinator.
            let parts = &mut selector.components;
            for i in (0..parts.len()).rev() {
                if parts[i] == Child {
                    parts.insert(i, HtmlNamespace);
                }
            }
            parts.push(HtmlNamespace);
        }
        sheet.insert_style(sheet.rules().len(), rule, &mut next_rule_id);
    }
    sheet
}

impl Stylesheet {
    /// Parse an independent sheet using an immutable grammar shared by its peers.
    #[must_use]
    pub fn parse_with_shared_registry(
        css: &str,
        origin: Origin,
        registry: &std::sync::Arc<CssPropertyRegistry>,
    ) -> Self {
        parse_with_grammar(css, origin, Some(registry), &mut 0)
    }

    /// Use the same counter for every parse and insertion in a script world.
    #[must_use]
    pub fn parse_with_ids(
        css: &str,
        origin: Origin,
        registry: &CssPropertyRegistry,
        next_rule_id: &mut u64,
    ) -> Self {
        parse_sheet(css, origin, Some(registry), next_rule_id)
    }
}

pub(crate) fn parse_sheet(
    css: &str,
    origin: Origin,
    registry: Option<&CssPropertyRegistry>,
    next_rule_id: &mut u64,
) -> Stylesheet {
    let grammar = registry.map(|r| std::sync::Arc::new(r.snapshot()));
    parse_with_grammar(css, origin, grammar.as_ref(), next_rule_id)
}

fn parse_with_grammar(
    css: &str,
    origin: Origin,
    grammar: Option<&std::sync::Arc<CssPropertyRegistry>>,
    next_rule_id: &mut u64,
) -> Stylesheet {
    let registry = grammar.map(AsRef::as_ref);
    let mut pi = ParserInput::new(css);
    let mut input = Parser::new(&mut pi);
    let mut sheet = Stylesheet {
        grammar_registry: grammar.cloned(),
        origin,
        ..Stylesheet::default()
    };
    let mut parser = RuleListParser {
        next_rule_id,
        nesting: 0,
        overflow: false,
        source_len: css.len(),
        css,
        sheet: &mut sheet,
        registry,
        stack: Vec::new(),
    };
    for item in StyleSheetParser::new(&mut input, &mut parser) {
        if let (Err((_, source)), Origin::Author) = (item, origin) {
            crate::dropped::rule(source, css);
        }
    }
    sheet
}

struct RuleListParser<'a> {
    next_rule_id: &'a mut u64,
    nesting: usize,
    overflow: bool,
    source_len: usize,
    /// The text being parsed.
    css: &'a str,
    sheet: &'a mut Stylesheet,
    stack: Vec<GroupId>,
    registry: Option<&'a CssPropertyRegistry>,
}

impl RuleListParser<'_> {
    fn at_rule_source(&self, input: &Parser<'_, '_>, start: cssparser::SourcePosition) -> String {
        let source = input.slice_from(start);
        if input.position().byte_index() == self.source_len {
            complete_body(source)
        } else {
            format!("{source}}}")
        }
    }
}

/// At-rule kind tag used as the prelude type.
enum AtRuleKind {
    /// `@keyframes <name>` — name is the keyframes identifier.
    Keyframes(String),
    /// `@page <selectors>` — prelude text for page pseudo-classes.
    Page(Vec<PageAlternative>),
    Group(Condition),
}

/// Each successful parse appends one child to the current list.
impl<'i> AtRuleParser<'i> for RuleListParser<'_> {
    type Prelude = AtRuleKind;
    type AtRule = ();
    type Error = ();

    fn parse_prelude<'t>(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::Prelude, ParseError<'i, ()>> {
        if name.eq_ignore_ascii_case("keyframes") || name.eq_ignore_ascii_case("-webkit-keyframes")
        {
            // CSS Animations Level 1 §3: <keyframes-name> = <custom-ident> | <string>
            let keyframes_name = if let Ok(ident) = input.try_parse(Parser::expect_ident_cloned) {
                if elidex_plugin::is_excluded_custom_ident(&ident)
                    || ident.eq_ignore_ascii_case("none")
                {
                    return Err(input.new_custom_error(()));
                }
                ident.to_string()
            } else {
                let string = input.expect_string()?.to_string();
                if string.is_empty() {
                    return Err(input.new_custom_error(()));
                }
                string
            };
            Ok(AtRuleKind::Keyframes(keyframes_name))
        } else if name.eq_ignore_ascii_case("page") {
            // CSS Paged Media L3 §4: @page <page-selector-list>? { ... }
            page::alternatives(input).map(AtRuleKind::Page)
        } else if name.eq_ignore_ascii_case("media") {
            // CSS Conditional Rules §5: @media <media-query-list> { <rule-list> }.
            // Parse the prelude (raw text) via the engine-independent SSoT
            // (#360, total — never errors). The block's rules are handled in
            // `parse_block` below.
            let start_pos = input.position();
            while input.next_including_whitespace_and_comments().is_ok() {}
            let prelude_text = crate::trim_css(input.slice_from(start_pos));
            Ok(AtRuleKind::Group(Condition::Media(parse_media_query_list(
                prelude_text,
            ))))
        } else if name.eq_ignore_ascii_case("supports") {
            let start = input.position();
            let matches = crate::supports::prelude(input, self.registry)
                .map_err(|()| input.new_custom_error(()))?;
            Ok(AtRuleKind::Group(Condition::Supports {
                matches,
                text: crate::trim_css(input.slice_from(start)).to_owned(),
            }))
        } else {
            Err(input.new_custom_error(()))
        }
    }

    fn parse_block<'t>(
        &mut self,
        prelude: Self::Prelude,
        start: &ParserState,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::AtRule, ParseError<'i, ()>> {
        let parent = self.stack.last().copied();
        let start = start.position();
        match prelude {
            AtRuleKind::Group(condition) => {
                if self.nesting + self.stack.len() >= MAX_AT_RULE_NESTING_DEPTH {
                    self.overflow = true;
                    return Err(input.new_custom_error(()));
                }
                let header = input.slice_from(start).to_owned();
                let rule_id = Stylesheet::allocate_rule_id(self.next_rule_id);
                let id = self.sheet.tree.create(parent, condition, header, rule_id);
                self.stack.push(id);
                let css = self.css;
                for item in StyleSheetParser::new(input, &mut *self) {
                    if let Err((_, source)) = item {
                        crate::dropped::rule(source, css);
                    }
                }
                self.stack.pop();
            }
            AtRuleKind::Keyframes(name) => {
                let body_start = input.position();
                while input.next_including_whitespace_and_comments().is_ok() {}
                let body = input.slice_from(body_start).to_owned();
                self.sheet
                    .tree
                    .append(parent, Child::Keyframes(self.sheet.keyframes_raw.len()));
                self.sheet.keyframes_raw.push(AtRule {
                    parent,
                    value: (name, body),
                    source: self.at_rule_source(input, start),
                });
            }
            AtRuleKind::Page(alternatives) => {
                let value = page::parse_body(input, alternatives, self.registry);
                self.sheet
                    .tree
                    .append(parent, Child::Page(self.sheet.page_rules.len()));
                self.sheet.page_rules.push(AtRule {
                    parent,
                    value,
                    source: self.at_rule_source(input, start),
                });
            }
        }
        Ok(())
    }
}

/// CSS Syntax 3 §4.3.7. An odd run of backslashes consumes the first
/// following space or tab as part of the identifier. Keep that byte
/// when trimming the whitespace before the opening brace.
fn selector_source(text: &str) -> &str {
    let text = text.trim_start_matches(crate::css_whitespace);
    let trimmed = text.trim_end_matches(crate::css_whitespace);
    if matches!(text.as_bytes().get(trimmed.len()), Some(b' ' | b'\t'))
        && trimmed.bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1
    {
        &text[..=trimmed.len()]
    } else {
        trimmed
    }
}

impl<'i> QualifiedRuleParser<'i> for RuleListParser<'_> {
    /// Capture the original prelude separately for owner write-back.
    type Prelude = (Vec<Selector>, String);
    /// Sentinel (`()`): the produced [`CssRule`] is pushed into `self.sheet.rules`
    /// (tagged with the enclosing conditional group), not returned — see the
    /// `AtRuleParser` impl doc.
    type QualifiedRule = ();
    type Error = ();

    fn parse_prelude<'t>(
        &mut self,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::Prelude, ParseError<'i, ()>> {
        let start_pos = input.position();
        let selectors = parse_selector_list(input).map_err(|()| input.new_custom_error(()))?;
        let selector_text = selector_source(input.slice_from(start_pos)).to_string();
        Ok((selectors, selector_text))
    }

    fn parse_block<'t>(
        &mut self,
        prelude: Self::Prelude,
        _location: &ParserState,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::QualifiedRule, ParseError<'i, ()>> {
        let (selectors, selector_text) = prelude;
        let body_start = input.position();

        let mut decl_parser = DeclarationListParser {
            registry: self.registry,
            in_page: false,
        };
        let mut declarations = Vec::new();

        for item in RuleBodyParser::new(input, &mut decl_parser) {
            match item {
                Ok(decls) => declarations.extend(decls),
                Err((_, source)) if self.sheet.origin == Origin::Author => {
                    crate::dropped::body(source, self.registry);
                }
                Err(_) => {}
            }
        }

        let body = input.slice_from(body_start);
        let body_text = if input.position().byte_index() == self.source_len {
            complete_body(body.trim_start_matches(crate::css_whitespace))
        } else {
            crate::trim_css(body).to_owned()
        };

        let order = u32::try_from(self.sheet.rules.len()).unwrap_or(u32::MAX);
        let rule_id = Stylesheet::allocate_rule_id(self.next_rule_id);
        let source_text = if body_text.is_empty() {
            format!("{selector_text} {{ }}")
        } else {
            format!("{selector_text} {{ {body_text} }}")
        };

        let parent = self.stack.last().copied();
        self.sheet
            .tree
            .append(parent, Child::Style(self.sheet.rules.len()));
        self.sheet.rules.push(CssRule {
            selectors,
            declarations,
            source_order: order,
            rule_id,
            source_text,
            selector_text,
            parent,
        });
        Ok(())
    }
}

pub(crate) struct DeclarationListParser<'a> {
    pub(crate) in_page: bool,
    pub(crate) registry: Option<&'a CssPropertyRegistry>,
}

impl<'i> DeclarationParser<'i> for DeclarationListParser<'_> {
    type Declaration = Vec<Declaration>;
    type Error = ();

    fn parse_value<'t>(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i, 't>,
        _start: &cssparser::ParserState,
    ) -> Result<Self::Declaration, ParseError<'i, ()>> {
        // CSS Variables Level 1 §2: custom properties (`--*`) are
        // case-sensitive — must preserve `--MyVar` vs `--myvar` so
        // `getPropertyValue('--MyVar')` against a stylesheet rule
        // doesn't miss.  `parse_declaration_block` (declaration.rs)
        // already does this; the stylesheet path was unconditionally
        // lowercasing and producing the asymmetry Copilot flagged.
        let property_name = if name.starts_with("--") {
            name.as_ref().to_string()
        } else {
            name.to_ascii_lowercase()
        };
        // Keep @page and its margin boxes at their existing support level.
        // The margin painter consumes widths without the corresponding styles
        // and colors, so expanding these would paint even a 'none' border.
        // See #11-page-margin-box-border-resolution.
        if self.in_page
            && matches!(
                property_name.as_str(),
                "border-width" | "border-style" | "border-color"
            )
        {
            return Err(input.new_custom_error(()));
        }
        let decls = parse_property_value(&property_name, input, self.registry);
        if decls.is_empty() {
            Err(input.new_custom_error(()))
        } else {
            // Check for !important after successfully parsing the value.
            let important = input.try_parse(cssparser::parse_important).is_ok();
            if important {
                Ok(decls
                    .into_iter()
                    .map(|mut d| {
                        d.important = true;
                        d
                    })
                    .collect())
            } else {
                Ok(decls)
            }
        }
    }
}

impl AtRuleParser<'_> for DeclarationListParser<'_> {
    type Prelude = ();
    type AtRule = Vec<Declaration>;
    type Error = ();
}

impl QualifiedRuleParser<'_> for DeclarationListParser<'_> {
    type Prelude = ();
    type QualifiedRule = Vec<Declaration>;
    type Error = ();
}

impl RuleBodyItemParser<'_, Vec<Declaration>, ()> for DeclarationListParser<'_> {
    fn parse_qualified(&self) -> bool {
        false
    }

    fn parse_declarations(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::declaration::parse_declaration_block;
    use elidex_plugin::{CssColor, CssValue};

    #[test]
    fn parse_single_rule() {
        let ss = parse_stylesheet("div { color: red; }", Origin::Author);
        assert_eq!(ss.rules.len(), 1);
        assert_eq!(ss.rules[0].selectors.len(), 1);
        assert_eq!(ss.rules[0].declarations.len(), 1);
        assert_eq!(ss.rules[0].declarations[0].property, "color");
        assert_eq!(
            ss.rules[0].declarations[0].value,
            CssValue::Color(CssColor::RED)
        );
    }

    #[test]
    fn parse_multiple_rules() {
        let css = "div { color: red; } p { display: block; }";
        let ss = parse_stylesheet(css, Origin::Author);
        assert_eq!(ss.rules.len(), 2);
    }

    #[test]
    fn media_block_flattened_into_rules() {
        // CSS Conditional §2: `@media` rules apply "as though they were at the
        // group rule's location" → flattened into `rules`, in source order,
        // each tagged with its condition chain. (Formerly `@media` was dropped.)
        let css = "@media screen { div { color: red; } } p { display: block; }";
        let ss = parse_stylesheet(css, Origin::Author);
        assert_eq!(ss.rules.len(), 2);
        // The `div` rule from inside @media, tagged with the `screen` condition.
        assert_eq!(ss.rules[0].selector_text, "div");
        assert_eq!(ss.rules[0].declarations[0].property, "color");
        assert_eq!(ss.tree.depth(ss.rules[0].parent), 1);
        // The sibling `p` rule, unconditional, keeps its later source order.
        assert_eq!(ss.rules[1].selector_text, "p");
        assert_eq!(ss.rules[1].declarations[0].property, "display");
        assert!(ss.rules[1].parent.is_none());
        assert!(ss.rules[0].source_order < ss.rules[1].source_order);
    }

    #[test]
    fn media_source_order_interleaves_with_siblings() {
        // CSS Cascade §6.1 source-order tiebreak must survive flattening: a rule
        // after an `@media` block gets a higher `source_order` than the block's
        // inner rules, and vice versa.
        let css = "div { color: red } @media screen { div { color: blue } }";
        let ss = parse_stylesheet(css, Origin::Author);
        assert_eq!(ss.rules.len(), 2);
        assert!(ss.rules[0].parent.is_none()); // bare `div{red}`
        assert_eq!(ss.tree.depth(ss.rules[1].parent), 1); // `@media` `div{blue}`
        assert!(ss.rules[0].source_order < ss.rules[1].source_order); // blue wins
    }

    #[test]
    fn nested_media_accumulates_condition_chain() {
        let css = "@media screen { @media (min-width: 1px) { x { top: 0 } } }";
        let ss = parse_stylesheet(css, Origin::Author);
        assert_eq!(ss.rules.len(), 1);
        assert_eq!(ss.rules[0].selector_text, "x");
        // Both ancestor conditions are retained, outermost first.
        assert_eq!(ss.tree.depth(ss.rules[0].parent), 2);
    }

    #[test]
    fn empty_media_block_produces_no_rules() {
        let ss = parse_stylesheet("@media screen {}", Origin::Author);
        assert!(ss.rules.is_empty());
    }

    #[test]
    fn deeply_nested_media_does_not_overflow() {
        // DoS guard: pathological `@media` nesting must not stack-overflow; the
        // over-cap block is dropped via CSS error recovery.
        let depth = MAX_AT_RULE_NESTING_DEPTH + 50;
        let css = format!(
            "{}x {{ top: 0 }}{}",
            "@media screen {".repeat(depth),
            "}".repeat(depth)
        );
        let ss = parse_stylesheet(&css, Origin::Author);
        // Either the rule is dropped (over cap) or retained with a bounded
        // chain; the contract is "no panic" + bounded depth.
        for rule in ss.rules() {
            assert!(ss.tree.depth(rule.parent) <= MAX_AT_RULE_NESTING_DEPTH);
        }
        // A sane nesting depth still parses + retains the chain.
        let ok = parse_stylesheet(
            "@media screen { @media print { y { left: 0 } } }",
            Origin::Author,
        );
        assert_eq!(ok.rules.len(), 1);
        assert_eq!(ok.tree.depth(ok.rules[0].parent), 2);
    }

    #[test]
    fn conditional_side_rules_keep_their_parent() {
        let sheet = parse_stylesheet(
            "@supports (display:grid) { @media print { @keyframes spin {} @page { size:A4 } } }",
            Origin::Author,
        );
        let parent = sheet.keyframes_raw[0].parent;
        assert_eq!(parent, sheet.page_rules[0].parent);
        assert_eq!(sheet.tree.depth(parent), 2);
        let mut env = crate::media::MediaEnvironment::default();
        assert!(!sheet.tree.active(parent, &env));
        env.medium = crate::media::Medium::Print;
        assert!(sheet.tree.active(parent, &env));
    }

    #[test]
    fn supports_rejects_invalid_preludes_but_retains_false_conditions() {
        let css = "@supports display:block {a{}}
           @supports (display:block) or (color:red) and (color:blue) {b{}}
           @supports (display:block) or garbage {c{}}
           @supports (column-count:2) {d{}}
           @supports not future(a) {e{}}";
        let sheet = parse_stylesheet(css, Origin::Author);
        assert_eq!(sheet.rules.len(), 2);
        let env = crate::media::MediaEnvironment::default();
        // Built-in-only fixtures do not implicitly acquire registered handlers.
        assert!(!sheet.tree.active(sheet.rules[0].parent, &env));
        assert!(sheet.tree.active(sheet.rules[1].parent, &env));
        assert!(crate::parse_single_rule("@supports (display:block){div{}}").is_none());
    }

    #[test]
    fn supports_and_media_share_one_depth_limit() {
        let pairs = MAX_AT_RULE_NESTING_DEPTH / 2;
        let css = format!(
            "{}a{{}}@supports (display:block){{b{{}}}}{}c{{}}",
            "@supports (display:block){@media screen{".repeat(pairs),
            "}}".repeat(pairs)
        );
        let sheet = parse_stylesheet(&css, Origin::Author);
        assert_eq!(sheet.rules.len(), 2);
        assert_eq!(
            sheet.tree.depth(sheet.rules[0].parent),
            MAX_AT_RULE_NESTING_DEPTH
        );
        assert!(sheet.rules[1].parent.is_none());
    }

    #[test]
    fn insert_rule_rejects_media() {
        // CSSOM `insertRule("@media …")` = a `CSSMediaRule` = deferred
        // (`#11-css-media-rule`) → reject (None), not a flattened bare rule.
        // (`super::` because a sibling test fn shadows the name in this module.)
        assert!(super::parse_single_rule("@media screen { div { color: red } }").is_none());
        // A plain qualified rule still parses, with an empty condition chain.
        let rule = super::parse_single_rule("div { color: red }").expect("plain rule parses");
        assert!(rule.parent.is_none());
    }

    #[test]
    fn keyframes_extracted() {
        let css = r"
            @keyframes fadeIn {
                from { opacity: 0; }
                to { opacity: 1; }
            }
            p { color: red; }
        ";
        let ss = parse_stylesheet(css, Origin::Author);
        assert_eq!(ss.rules.len(), 1, "only the p rule should be in rules");
        assert_eq!(ss.keyframes_raw.len(), 1);
        assert_eq!(ss.keyframes_raw[0].value.0, "fadeIn");
        assert!(ss.keyframes_raw[0].value.1.contains("opacity"));
    }

    #[test]
    fn webkit_keyframes_extracted() {
        let css = "@-webkit-keyframes slide { from { left: 0; } to { left: 100px; } }";
        let ss = parse_stylesheet(css, Origin::Author);
        assert_eq!(ss.keyframes_raw.len(), 1);
        assert_eq!(ss.keyframes_raw[0].value.0, "slide");
    }

    #[test]
    fn multiple_keyframes() {
        let css = r"
            @keyframes a { from { opacity: 0; } to { opacity: 1; } }
            @keyframes b { 0% { width: 0; } 100% { width: 100px; } }
            div { color: red; }
        ";
        let ss = parse_stylesheet(css, Origin::Author);
        assert_eq!(ss.rules.len(), 1);
        assert_eq!(ss.keyframes_raw.len(), 2);
        assert_eq!(ss.keyframes_raw[0].value.0, "a");
        assert_eq!(ss.keyframes_raw[1].value.0, "b");
    }

    #[test]
    fn parse_inline_declarations() {
        let decls = parse_declaration_block("color: red; margin: 10px");
        // color: 1 decl + margin: 4 decls = 5
        assert_eq!(decls.len(), 5);
        assert_eq!(decls[0].property, "color");
        assert_eq!(decls[1].property, "margin-top");
    }

    #[test]
    fn source_order_preserved() {
        let css = "a { color: red; } b { color: blue; } c { color: green; }";
        let ss = parse_stylesheet(css, Origin::Author);
        assert_eq!(ss.rules.len(), 3);
        assert_eq!(ss.rules[0].source_order, 0);
        assert_eq!(ss.rules[1].source_order, 1);
        assert_eq!(ss.rules[2].source_order, 2);
    }

    #[test]
    fn selector_list_rule() {
        let ss = parse_stylesheet("h1, h2 { color: blue; }", Origin::Author);
        assert_eq!(ss.rules.len(), 1);
        assert_eq!(ss.rules[0].selectors.len(), 2);
    }

    #[test]
    fn empty_stylesheet() {
        let ss = parse_stylesheet("", Origin::Author);
        assert!(ss.rules.is_empty());
    }

    #[test]
    fn important_declaration() {
        let ss = parse_stylesheet("div { color: red !important; }", Origin::Author);
        assert_eq!(ss.rules.len(), 1);
        assert!(ss.rules[0].declarations[0].important);
    }

    #[test]
    fn name_keyword_rejects_excluded_identifiers_and_empty_strings() {
        for name in [
            "default",
            "DeFaUlT",
            "ReVeRt-RuLe",
            r"def\61 ult",
            r#""""#,
            "NONE",
            "InHerit",
            "Revert-Layer",
            "UNSET",
            "initial",
            "revert",
        ] {
            let css = format!("@keyframes {name} {{ from {{ opacity:0 }} }}");
            assert!(
                parse_stylesheet(&css, Origin::Author)
                    .keyframes_raw
                    .is_empty(),
                "{name}"
            );
        }
        for name in [
            "DefaultName",
            "revert-rules",
            r#""default""#,
            r#""revert-rule""#,
            r#""none""#,
            r#""INITIAL""#,
        ] {
            let css = format!("@keyframes {name} {{ from {{ opacity:0 }} }}");
            assert_eq!(
                parse_stylesheet(&css, Origin::Author).keyframes_raw.len(),
                1,
                "{name}"
            );
        }
    }

    #[test]
    fn keyframes_quoted_name() {
        let css = r#"@keyframes "quoted-name" { from { opacity: 0; } to { opacity: 1; } }"#;
        let ss = parse_stylesheet(css, Origin::Author);
        assert_eq!(ss.keyframes_raw.len(), 1);
        assert_eq!(ss.keyframes_raw[0].value.0, "quoted-name");
    }

    #[test]
    fn keyframes_none_rejected() {
        let css = "@keyframes none { from { opacity: 0; } to { opacity: 1; } }";
        let ss = parse_stylesheet(css, Origin::Author);
        assert!(
            ss.keyframes_raw.is_empty(),
            "@keyframes none should be rejected"
        );
    }

    #[test]
    fn keyframes_initial_rejected() {
        let css = "@keyframes initial { from { opacity: 0; } to { opacity: 1; } }";
        let ss = parse_stylesheet(css, Origin::Author);
        assert!(
            ss.keyframes_raw.is_empty(),
            "@keyframes initial should be rejected"
        );
    }
}
