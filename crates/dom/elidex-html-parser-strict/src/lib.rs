//! Strict HTML parser for elidex.
//!
//! This crate is the SoT for "strict mode" HTML parsing in elidex:
//! valid HTML5 only, no error recovery (adoption agency / foster
//! parenting / misnested-formatting reconstruction are not implemented
//! by design). The first parse error encountered aborts with
//! [`StrictParseError`].
//!
//! # Spec coverage
//!
//! WHATWG HTML §13.2 "Parsing HTML documents":
//!
//! - `§13.2.5` Tokenization — the strict-reachable states (the two
//!   bogus *recovery* states are omitted: their entry conditions are
//!   rejected, not recovered) + `§13.5` named character reference table.
//! - `§13.2.4` Parse state + `§13.2.6` Tree construction — 21 insertion
//!   modes (error branches excluded by the strict no-recovery contract),
//!   `§13.2.6.5` inline foreign content (SVG / MathML, handled as a
//!   `§13.2.6` dispatcher branch rather than a 22nd insertion mode), and
//!   HTML `§4.12.3` / DOM `§4.9` declarative shadow root attach.
//! - `§13.2.7` The end — stop parsing (the deferred / async script
//!   timing steps 5 / 7 are the consumer's concern, not the parser's).
//!
//! Foreign-content attribute-namespace binding (XLink / xml / xmlns
//! prefixes → namespace URIs) is deferred to the attribute-namespace data
//! model (`#11-xml-namespace`); the prefixed attribute names are retained
//! verbatim under the current flat attribute map.
//!
//! # Engine independence
//!
//! Per the Layering mandate (`CLAUDE.md` "Layering check —
//! Engine-indep API mapping" section of the Phase A plan), this crate
//! uses elidex-ecs and elidex-plugin for tree and string types. No VM / script-session / DOM-API
//! coupling. The tree builder calls `EcsDom::create_element_with_owner`,
//! `EcsDom::create_text_with_owner`, `EcsDom::create_comment_with_owner`,
//! `EcsDom::create_document_root`, `EcsDom::append_child`, and
//! `EcsDom::attach_shadow_with_init` directly — same API surface as
//! the existing compat path in `crates/dom/elidex-html-parser/src/convert.rs`.

mod error;
mod result;
mod shadow_attrs;
mod tokenizer;
mod tree_builder;

pub use error::StrictParseError;
pub use result::{
    mark_created_before_base, ParseFragmentOptions, ParseResult, ParseTier, ParsedScripts,
};
pub use shadow_attrs::shadow_init_from_attrs;

/// HTML §13.2.4.5. The two parser flags are independent.
#[derive(Clone, Copy, Debug)]
pub struct ParseDocumentOptions {
    /// Parse noscript contents as raw text when enabled.
    pub scripting_enabled: bool,
    /// HTML §13.2.6.4.4, allow a declarative shadow template to attach a root.
    pub allow_declarative_shadow: bool,
}

impl ParseDocumentOptions {
    /// A scripting-enabled navigation.
    pub const PAGE: Self = Self {
        scripting_enabled: true,
        allow_declarative_shadow: true,
    };
}

/// Borrow decoded markup without replacing isolated UTF-16 units.
#[derive(Clone, Copy)]
pub enum Markup<'a> {
    Scalar(&'a str),
    Units(&'a elidex_plugin::DomString),
}

impl<'a> From<&'a str> for Markup<'a> {
    fn from(text: &'a str) -> Self {
        Self::Scalar(text)
    }
}

impl<'a> From<&'a String> for Markup<'a> {
    fn from(text: &'a String) -> Self {
        Self::Scalar(text)
    }
}

impl<'a> From<&'a elidex_plugin::DomString> for Markup<'a> {
    fn from(text: &'a elidex_plugin::DomString) -> Self {
        text.as_scalar().map_or(Self::Units(text), Self::Scalar)
    }
}

/// Parse an HTML5 document in strict mode.
///
/// Returns `Ok(ParseResult)` if the input is fully-conforming HTML5 (no
/// WHATWG HTML §13.2.2 parse error), otherwise `Err(StrictParseError)`
/// at the first parse error encountered — strict mode performs no error
/// recovery (no foster parenting, adoption agency, or misnested-tag
/// reconstruction).
///
/// The returned [`ParseResult`] owns the populated `EcsDom` and the
/// document root entity. `errors` is always empty on the `Ok` path and
/// `encoding` is always `None` (strict mode takes decoded input — no
/// charset detection).
///
/// # Spec reference
///
/// WHATWG HTML §13.2 "Parsing HTML documents": §13.2.5 tokenization →
/// §13.2.6 tree construction → §13.2.7 "The end" (stop parsing). See the
/// crate-level docstring for the full per-section coverage map.
pub fn parse_strict<'a>(
    options: ParseDocumentOptions,
    html: impl Into<Markup<'a>>,
) -> Result<ParseResult, StrictParseError> {
    tree_builder::TreeBuilder::build(options, html)
}

/// Parse `html` as an HTML fragment in strict mode (WHATWG HTML §13.4
/// "Parsing HTML fragments").
///
/// `context` is the context element (e.g. the `innerHTML` target) in `dom`;
/// its tag, namespace, and ancestor chain select the tokenizer's initial
/// state (§13.4: set the state of the tokenization stage), the insertion mode
/// (§13.4: reset the insertion mode appropriately), and the form element
/// pointer (§13.4: the form element pointer).
/// `opts.allow_declarative_shadow` is the algorithm's allowDeclarativeShadowRoots
/// argument.
///
/// Returns the fragment's top-level nodes **detached** (parentless) in `dom`,
/// in tree order — the spec's "return fragment" (the root's children, §13.4:
/// the redirection-map entry for root). The caller
/// places them (e.g. replaces the context element's children for `innerHTML`).
/// The synthetic `<html>` root the algorithm builds under is internal and is
/// despawned before returning.
///
/// `context` is never mutated. On the first WHATWG HTML §13.2.2 parse error
/// the parse aborts with `Err(StrictParseError)` (strict mode performs no
/// error recovery) and the partial subtree is torn down, leaving `dom`
/// pristine — so a strict-first dispatcher can fall back to the tolerant
/// backend over an uncontaminated dom.
///
/// Fires no creation event. Production code parses fragments through
/// `elidex_html_parser::parse_fragment_progressive_checked`, which fires
/// `MutationEvent::SubtreeCreated` for each returned root (T3-pre memo §4.3).
pub fn parse_fragment_strict<'a>(
    html: impl Into<Markup<'a>>,
    context: elidex_ecs::Entity,
    dom: &mut elidex_ecs::EcsDom,
    opts: ParseFragmentOptions,
) -> Result<Vec<elidex_ecs::Entity>, StrictParseError> {
    parse_fragment_strict_checked(html, context, dom, opts).map_err(|error| match error {
        TreeBuildError::Markup(error) => error,
        TreeBuildError::DamagedTree => StrictParseError {
            errors: vec!["fragment teardown rejected".into()],
        },
    })
}

/// Only a markup error permits retry with the tolerant parser.
#[derive(Debug)]
pub enum TreeBuildError {
    Markup(StrictParseError),
    DamagedTree,
}

/// HTML §13.2.6 in a new HTML Document in the caller's world. The
/// caller owns finalization and publishes the creation event on success.
///
/// # Errors
/// A markup error permits retry. A failed teardown does not.
pub fn parse_detached_document(
    options: ParseDocumentOptions,
    html: Markup<'_>,
    window: &mut elidex_ecs::DispatcherTake<'_>,
) -> Result<elidex_ecs::Entity, TreeBuildError> {
    let dom = window.dom();
    let document = dom.create_document_node();
    let mut parser = tree_builder::TreeBuilder::document_parser(options, html, dom, document);
    match parser.drive_document() {
        Ok(()) => Ok(document),
        Err(error) => Err(parser.rollback(error)),
    }
}

/// Parse a fragment, preserving whether the throwaway tree could be retired.
///
/// Fires no creation event. Production code parses fragments through
/// `elidex_html_parser::parse_fragment_progressive_checked`, which fires
/// `MutationEvent::SubtreeCreated` for each returned root (T3-pre memo §4.3).
pub fn parse_fragment_strict_checked<'a>(
    html: impl Into<Markup<'a>>,
    context: elidex_ecs::Entity,
    dom: &mut elidex_ecs::EcsDom,
    opts: ParseFragmentOptions,
) -> Result<Vec<elidex_ecs::Entity>, TreeBuildError> {
    tree_builder::TreeBuilder::build_fragment(html.into(), dom, context, opts)
}

/// HTML §13.4 initializes the fragment's form pointer from its ordinary ancestors.
#[must_use]
pub fn fragment_form_ancestor(
    dom: &elidex_ecs::EcsDom,
    context: elidex_ecs::Entity,
) -> Option<elidex_ecs::Entity> {
    let mut node = Some(context);
    while let Some(entity) = node {
        if dom.is_shadow_root(entity) {
            break;
        }
        if dom.matches_element_name(entity, elidex_ecs::ElementNameQuery::Html("form")) {
            return Some(entity);
        }
        node = dom.get_parent(entity);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::{EcsDom, Entity, TextContent};

    #[test]
    fn detached_document_rollback_reclaims_template_owner() {
        use elidex_ecs::DispatcherTake;
        use std::collections::HashSet;
        let entities = |dom: &EcsDom| dom.world().query::<Entity>().iter().collect::<HashSet<_>>();
        let mut dom = EcsDom::new();
        let page = dom.create_document_root();
        let owner = dom.appropriate_template_contents_owner_document(page);
        let before = entities(&dom);
        let options = ParseDocumentOptions {
            scripting_enabled: false,
            allow_declarative_shadow: false,
        };
        let source =
            "<!doctype html><html><head></head><body><template><p>x</p></template></body></html>";
        let mut window = DispatcherTake::open(&mut dom);
        // The complete prefix reaches the template and creates its own owner.
        let doc = parse_detached_document(options, source.into(), &mut window).unwrap();
        let template = find_tag(window.dom(), doc, "template").unwrap();
        let contents = window.dom().template_contents_fragment(template).unwrap();
        let built_owner = window.dom().node_document(contents).unwrap();
        assert_ne!(built_owner, owner);
        assert!(window.dom().is_inert_template_document(built_owner));
        assert!(window.dom().despawn_subtree(doc));
        assert_eq!(entities(window.dom()), before);

        let broken = format!("{source}</bad>");
        let result = parse_detached_document(options, broken.as_str().into(), &mut window);
        assert!(matches!(result, Err(TreeBuildError::Markup(_))));
        assert_eq!(
            entities(window.dom()),
            before,
            "strict rollback before recovery"
        );
        window.close();
        assert_eq!(entities(&dom), before);
    }

    /// Recursively find the first element with the given tag.
    fn find_tag(dom: &EcsDom, parent: Entity, tag: &str) -> Option<Entity> {
        for child in dom.children_iter(parent) {
            if dom.matches_element_name(child, elidex_ecs::ElementNameQuery::Local(tag)) {
                return Some(child);
            }
            if let Some(found) = find_tag(dom, child, tag) {
                return Some(found);
            }
        }
        None
    }

    /// Concatenate text content of an element's direct children.
    fn child_text(dom: &EcsDom, parent: Entity) -> String {
        let mut out = String::new();
        for child in dom.children_iter(parent) {
            if let Ok(tc) = dom.world().get::<&TextContent>(child) {
                out.push_str(&tc.0.to_scalar());
            }
        }
        out
    }

    #[test]
    fn strict_valid_html_produces_populated_dom() {
        // End-to-end through the public API: a valid document yields a
        // *populated* `ParseResult` — the delegation actually builds a
        // tree, not just an empty `Ok`. The full tree-construction shape
        // is golden-tested in `tree_builder/tests.rs`; here we only need
        // one walk to prove the public seam delivers a real DOM.
        let html = "<!DOCTYPE html><html><head></head><body><p>Hello</p></body></html>";
        let result = parse_strict(crate::ParseDocumentOptions::PAGE, html).expect("valid HTML5");
        let p = find_tag(&result.dom, result.document, "p").expect("p in tree");
        assert_eq!(child_text(&result.dom, p), "Hello");
    }

    #[test]
    fn strict_rejects_misnested_tags_with_messages() {
        // `</div>` closes while `<span>` is the current node — a
        // §13.2.6.4.7 "any other end tag" parse error that strict mode
        // rejects (no recovery). `unwrap_err` proves rejection; the loop
        // checks every reported message is non-empty.
        let html = "<!DOCTYPE html><html><head></head><body><div><span></div></body></html>";
        let err = parse_strict(crate::ParseDocumentOptions::PAGE, html).unwrap_err();
        assert!(!err.errors.is_empty());
        for msg in &err.errors {
            assert!(!msg.is_empty());
        }
    }

    #[test]
    fn strict_requires_doctype() {
        // Strict mode requires a document to begin with `<!DOCTYPE html>`
        // (§13.2.6.4.1): EOF or any tag before a DOCTYPE is the
        // "missing-doctype" parse error — empty input and a bare
        // `<html>` are both rejected, not coerced into quirks mode.
        assert!(parse_strict(crate::ParseDocumentOptions::PAGE, "").is_err());
        assert!(parse_strict(crate::ParseDocumentOptions::PAGE, "<html></html>").is_err());
    }

    #[test]
    fn strict_success_contract() {
        // The `ParseResult` Ok-path contract: an empty `errors` list and
        // no detected encoding (`&str` input — no charset detection).
        let html = "<!DOCTYPE html><html><head></head><body></body></html>";
        let result = parse_strict(crate::ParseDocumentOptions::PAGE, html).expect("valid HTML5");
        assert!(
            result.errors.is_empty(),
            "Ok path reports an empty error list"
        );
        assert!(
            result.encoding.is_none(),
            "strict mode never detects an encoding"
        );
    }
}
