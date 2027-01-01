//! HTML parser for elidex.
//!
//! Parses HTML5 documents into an ECS-backed DOM tree. Conforming documents
//! take the strict parser (design doc §11.3 Tier-1); html5ever is the tolerant
//! fallback (Tier-2) and the backend for the bare string/fragment entry points.
//!
//! Entry points:
//! - [`parse_progressive_dom`] and [`parse_progressive_str`] — decoded documents.
//! - [`parse_fragment_progressive_checked`] — decoded fragments with verified teardown.
//! - [`parse_html`] — UTF-8 string input, tolerant html5ever (§11.3 Tier-2).
//! - [`parse_progressive`] — raw byte input: charset auto-detection + §11.3
//!   strict-first dispatch (Tier-1) with a tolerant fallback (Tier-2).
//! - [`parse_strict`] — strict mode that rejects documents with parse errors.

pub mod charset;
mod convert;
mod created;
mod element_init;
mod recover;
mod transport;

use transport::Transport;

pub use charset::{detect_and_decode, DecodeResult, EncodingConfidence};
// `ParseResult`, `ParseTier`, `ParseFragmentOptions` and `StrictParseError`
// are owned by the engine-independent `elidex-html-parser-strict` crate (the
// strict-mode SoT). They are
// re-exported here so existing `elidex_html_parser::…` import paths keep
// working; the tolerant html5ever entry points below produce the same
// `ParseResult` type (tagged `ParseTier::Recovered`).
//
// `parse_strict` is intentionally NOT re-exported: this crate defines its
// own [`parse_strict`] wrapper (below) that runs the derived-component pass,
// so every public document entry point (`parse_html` / `parse_progressive` /
// `parse_strict`) yields a complete `ParseResult`. Neither backend's fragment
// entry is reachable through this crate: every fragment caller goes through
// `parse_fragment_progressive_checked`, which runs the fragment
// derived-component pass and fires the creation event.
pub use elidex_html_parser_strict::{
    Markup, ParseDocumentOptions, ParseFragmentOptions, ParseResult, ParseTier, ParsedScripts,
    StrictParseError,
};

use convert::convert_document;
use html5ever::ParseOpts;
use recover::{Converted, Recovery};

/// Parse an HTML5 document from a UTF-8 string.
///
/// Uses html5ever for spec-compliant parsing with full error recovery.
/// Parse warnings are collected in [`ParseResult::errors`].
#[must_use]
pub fn parse_html(options: ParseDocumentOptions, html: &str) -> ParseResult {
    recover_document(options, html.into())
}

fn recover_document(options: ParseDocumentOptions, input: Markup<'_>) -> ParseResult {
    let (tree, mode) = recover_tree(options, input);
    convert_document(options, tree, mode)
}

fn recover_tree(options: ParseDocumentOptions, input: Markup<'_>) -> (recover::Tree, Transport) {
    let (mode, html) = Transport::prepare(input);
    let tree = Recovery::document(decoded_options(options.scripting_enabled)).one(html.as_ref());
    (tree, mode)
}

/// HTML §8.5.1, parse a full HTML document without replacing the page.
/// A failed strict tree must be retired before recovery. Only the completed
/// tree queues a creation event, delivered after the caller finalizes it.
/// Returns None if teardown could not verify the partial tree.
pub fn parse_detached_html(
    options: ParseDocumentOptions,
    input: &elidex_plugin::DomString,
    window: &mut elidex_ecs::DispatcherTake<'_>,
) -> Option<elidex_ecs::Entity> {
    use elidex_html_parser_strict::{parse_detached_document, TreeBuildError};
    let html = Markup::from(input);
    let document = match parse_detached_document(options, html, window) {
        Ok(document) => {
            element_init::derive_element_components(window.dom(), document);
            document
        }
        Err(TreeBuildError::Markup(_)) => {
            let (tree, mode) = recover_tree(options, html);
            let dom = window.dom();
            let document = dom.create_document_node();
            convert::convert_into(options, &tree, mode, dom, document);
            document
        }
        Err(TreeBuildError::DamagedTree) => return None,
    };
    window
        .dom()
        .fire_subtree_created(document, elidex_ecs::CreationCause::FragmentParse);
    Some(document)
}

fn decoded_options(scripting_enabled: bool) -> ParseOpts {
    let mut opts = ParseOpts::default();
    // Byte-stream BOM handling precedes this entry. FEFF in decoded markup is data.
    opts.tokenizer.discard_bom = false;
    opts.tree_builder.scripting_enabled = scripting_enabled;
    opts
}

/// Parse a conforming HTML5 document with the strict (Tier-1) backend.
///
/// Wrapper over [`elidex_html_parser_strict::parse_strict`] that runs the
/// canonical derived-component pass (`element_init`) on success, so the
/// public strict entry point produces the same complete [`ParseResult`] —
/// `CustomElementState` (HTML §4.13.3) / `IframeData`
/// (§4.8.5) attached — as [`parse_html`] and [`parse_progressive`]. The
/// strict tree-builder crate itself stays DOM-semantics-free (no
/// `elidex-custom-elements` dep); the derivation lives one layer up here.
///
/// # Errors
/// Propagates the [`StrictParseError`] from the strict backend when the
/// input is not conforming HTML5 (callers fall back to [`parse_html`]).
pub fn parse_strict<'a>(
    options: ParseDocumentOptions,
    html: impl Into<Markup<'a>>,
) -> Result<ParseResult, StrictParseError> {
    let mut result = elidex_html_parser_strict::parse_strict(options, html)?;
    element_init::derive_element_components(&mut result.dom, result.document);
    Ok(result)
}

/// Parse an HTML fragment string into **detached** child nodes — the tolerant
/// (§11.3 Tier-2) backend for the WHATWG HTML §13.4 fragment-parsing algorithm.
///
/// `context` is the fragment-context element; its tag and namespace select
/// html5ever's parsing rules (§13.4: the new HTML parser's fragment context
/// element, and the tokenization stage state switched on it). Returns the fragment's
/// top-level nodes **detached** (parentless) in tree order (§13.4: return fragment),
/// with their node document set to `context`'s owner document. `context` is
/// **not** mutated; the caller places the returned nodes.
///
/// Structurally mirrors the strict backend's `parse_fragment_strict`: build
/// under a synthetic throwaway document + `<html>` root, then return root's
/// children via the shared [`elidex_ecs::EcsDom::finish_detached_fragment`]
/// teardown — so a strict-first dispatcher ([`parse_fragment_progressive`])
/// routes either backend through one detached-return contract
/// (One-issue-one-way). Returns `None` when the parser cannot verify its throwaway
/// tree.
///
/// Fires no creation event: [`parse_fragment_progressive_checked`], its only
/// production caller, fires `MutationEvent::SubtreeCreated` for each returned root
/// (T3-pre memo §4.3).
fn parse_html_fragment_checked<'a>(
    html: impl Into<Markup<'a>>,
    context: elidex_ecs::Entity,
    dom: &mut elidex_ecs::EcsDom,
    opts: ParseFragmentOptions,
) -> Option<Vec<elidex_ecs::Entity>> {
    use html5ever::{ns, LocalName, QualName};
    // Source and context share one decoder. A non-scalar context also
    // requires escaping literal markers in otherwise scalar markup.
    let escape_context = dom
        .world()
        .get::<&elidex_ecs::Attributes>(context)
        .is_ok_and(|attrs| {
            attrs
                .iter()
                .any(|(name, value)| name.as_scalar().is_none() || value.as_scalar().is_none())
        });
    let (mode, html) = Transport::prepare_with_context(html.into(), escape_context);

    // §13.4 (fragment context element): derive the context QualName (local name + namespace)
    // from the context entity. The unified detached-return signature carries
    // the entity, so the namespace is *derived*, not hardcoded to HTML — this
    // eliminates the old HTML-ns fork (One-issue-one-way). A context with no
    // `TagType` falls back to "div" (HTML §13.4 "Any other element" generic
    // context, the safe default).
    let local = dom
        .classify_known_element(context, |_, local| local.to_owned())
        .unwrap_or_else(|| "div".to_owned());
    let context_ns = match dom.namespace_of(context) {
        elidex_ecs::Namespace::Svg => ns!(svg),
        elidex_ecs::Namespace::MathMl => ns!(mathml),
        elidex_ecs::Namespace::Html => ns!(html),
    };
    let context_name = QualName::new(
        None,
        context_ns,
        LocalName::from(mode.context(&local).as_ref()),
    );
    let sink = markup5ever_rcdom::RcDom::default();
    let attrs = dom
        .world()
        .get::<&elidex_ecs::Attributes>(context)
        .map_or_else(
            |_| Vec::new(),
            |attrs| {
                attrs
                    .iter()
                    .map(|(name, value)| html5ever::Attribute {
                        name: QualName::new(
                            None,
                            ns!(),
                            LocalName::from(mode.context_value(name).as_ref()),
                        ),
                        value: mode.context_value(value).as_ref().into(),
                    })
                    .collect()
            },
        );
    let element = html5ever::tree_builder::create_element(&sink, context_name, attrs);
    let form = elidex_html_parser_strict::fragment_form_ancestor(dom, context).map(|ancestor| {
        if ancestor == context {
            element.clone()
        } else {
            html5ever::tree_builder::create_element(
                &sink,
                QualName::new(None, ns!(html), LocalName::from("form")),
                Vec::new(),
            )
        }
    });
    let scripting = !opts.scripting_disabled;
    let tree = Recovery::fragment(sink, decoded_options(scripting), element, scripting, form)
        .one(html.as_ref());

    // html5ever wraps the fragment children under a single synthetic `<html>`
    // element; unwrap to the handle whose children are the real fragment roots
    // (else use the document handle directly).
    let children_owner = {
        let roots = tree.rc_dom.document.children.borrow();
        match roots.as_slice() {
            [only] => match &only.data {
                markup5ever_rcdom::NodeData::Element { name, .. }
                    if name.local.as_str() == "html" =>
                {
                    only.clone()
                }
                _ => tree.rc_dom.document.clone(),
            },
            _ => tree.rc_dom.document.clone(),
        }
    };

    // Build the converted subtree under a synthetic throwaway document +
    // `<html>` root (the shared prologue both backends use; mutation dispatch is
    // suppressed while `window` is open), then return root's children detached via
    // the shared teardown.
    let (mut window, document, root) = dom.begin_detached_fragment(context);
    let dom = window.dom();
    // The template start tag (§13.2.6.4.4) takes declarativeShadowHostElement to
    // be the current node, not the adjusted current node, and hostIsRoot (the
    // fragment root also has a redirection-map entry) makes a top-level
    // `<template shadowrootmode>` a regular template: `context` is never mutated.
    // `convert_fragment_top_level` therefore never attaches; nested templates
    // attach to their real parent. Every converted node, template contents
    // included, takes its node document from the entry over its converted
    // parent; `root` redirects to the context's node document (*initialize an HTML fragment parser* step 15),
    // so nothing the build creates holds the throwaway `document`, which would
    // dangle once it is destroyed (Codex PR380 R2).
    let mut converted = Converted::default();
    convert::convert_fragment_top_level(&children_owner, root, dom, opts, mode, &mut converted);
    let mut scripts = ParsedScripts::of_fragment(dom, context, opts);
    converted.report(&tree, dom, &mut scripts);
    let detached = dom.finish_detached_fragment(root, document);
    // Closed before the caller places `detached`, so the placement fires events.
    window.close();
    detached
}

/// Parse an already-decoded HTML5 string with `§11.3` progressive
/// degradation — the `&str` twin of [`parse_progressive`].
///
/// Tries the strict (Tier-1) parser first: conforming HTML5 takes the fast
/// strict path ([`ParseTier::Clean`]). On the first strict parse error (a
/// WHATWG HTML `§13.2.2` parse error) it falls back to the tolerant
/// html5ever backend (Tier-2 rule-based recovery, [`ParseTier::Recovered`])
/// over the *same* text. This is the single try-strict-or-tolerant decision
/// site; [`parse_progressive`] (byte input) wraps it with charset detection.
///
/// Use this for whole-document input that is **already a `&str`** (no charset
/// step to run): the in-process shell pipeline (blank-tab markup, iframe
/// `srcdoc`, `about:blank`, tests). `encoding` stays `None` — the bare-`&str`
/// contract, matching [`parse_strict`] / [`parse_html`] (see
/// [`ParseResult::encoding`]).
///
/// The fallback is correctness-safe: the strict parser rejects
/// conservatively (no error recovery), so the worst case is the same tree the
/// tolerant backend would have produced on its own. Both arms attach the
/// parser-owned derived components (the local [`parse_strict`] wrapper runs
/// `derive_element_components` on success; the tolerant fallback derives inline
/// via `convert_node`), so the returned tree carries the CustomElementState /
/// IframeData components either way.
#[must_use]
pub fn parse_progressive_str(options: ParseDocumentOptions, html: &str) -> ParseResult {
    progressive(options, html.into())
}

/// Parse already-decoded document markup, preserving every UTF-16 code unit.
#[must_use]
pub fn parse_progressive_dom(
    options: ParseDocumentOptions,
    html: &elidex_plugin::DomString,
) -> ParseResult {
    progressive(options, html.into())
}

fn progressive(options: ParseDocumentOptions, html: Markup<'_>) -> ParseResult {
    parse_strict(options, html).unwrap_or_else(|_| recover_document(options, html))
}

/// Parse an HTML5 document from raw bytes with `§11.3` progressive
/// degradation (browser mode).
///
/// Detects the character encoding once, up front, then runs the str-input
/// strict-first dispatch [`parse_progressive_str`] over the decoded text (no
/// re-decode) and stamps the detected encoding. `charset_hint` is the HTTP
/// `Content-Type` header's `charset` parameter, if available. The resulting
/// [`ParseResult::tier`] records which tier ran, making the strict-vs-fallback
/// gradient observable (`§11.3`).
#[must_use]
pub fn parse_progressive(
    options: ParseDocumentOptions,
    bytes: &[u8],
    charset_hint: Option<&str>,
) -> ParseResult {
    let decoded = detect_and_decode(bytes, charset_hint);
    let mut result = parse_progressive_str(options, &decoded.text);
    result.encoding = Some(decoded.encoding);
    result
}

/// Parse an HTML fragment with `§11.3` progressive degradation — the fragment
/// twin of [`parse_progressive`], and the single entry point every fragment
/// caller (innerHTML / outerHTML / insertAdjacentHTML) routes through.
///
/// Tries the strict (Tier-1) fragment parser first; conforming fragments take
/// the fast strict path. On the first WHATWG HTML `§13.2.2` parse error it
/// falls back to the tolerant html5ever backend (`parse_html_fragment_checked`) over
/// an **uncontaminated** `dom` (the strict parser rolls back its partial
/// subtree on reject, leaving `dom` pristine — `parse_fragment_strict`'s
/// contract). Both backends honour the identical detached-return contract: the
/// fragment's top-level nodes come back parentless, adopted into `context`'s
/// owner document, with `context` itself unmodified — the caller places them.
///
/// `opts.allow_declarative_shadow` selects `innerHTML` (false) vs
/// `setHTMLUnsafe` (true) semantics.
#[must_use]
pub fn parse_fragment_progressive<'a>(
    html: impl Into<Markup<'a>>,
    context: elidex_ecs::Entity,
    dom: &mut elidex_ecs::EcsDom,
    opts: ParseFragmentOptions,
) -> Vec<elidex_ecs::Entity> {
    parse_fragment_progressive_checked(html, context, dom, opts).unwrap_or_default()
}

/// [`parse_fragment_progressive`], but `None` when the parser cannot verify its
/// throwaway tree.
///
/// Every production fragment parse returns its nodes through this function (HTML
/// §13.4 *HTML fragment parsing algorithm* step 7), so it is the one place that fires
/// [`MutationEvent::SubtreeCreated`](elidex_ecs::MutationEvent::SubtreeCreated) with
/// the cause `FragmentParse`: once per returned root, in the returned order, after
/// the window of either backend has closed and before the caller places the root. A
/// new path that creates nodes by parsing a fragment must go through it, or its
/// elements get no creation processing (T3-pre memo §4.3).
pub fn parse_fragment_progressive_checked<'a>(
    html: impl Into<Markup<'a>>,
    context: elidex_ecs::Entity,
    dom: &mut elidex_ecs::EcsDom,
    opts: ParseFragmentOptions,
) -> Option<Vec<elidex_ecs::Entity>> {
    let html = html.into();
    let strict = elidex_html_parser_strict::parse_fragment_strict_checked(html, context, dom, opts);
    let roots = match strict {
        Ok(roots) => {
            // The strict tree-builder crate is DOM-semantics-free, so the
            // parser-owned derived components (CustomElementState §4.13.3 /
            // IframeData §4.8.5) are attached here — the same
            // `derive_element_components` pass `parse_strict` runs for whole
            // documents (the tolerant backend derives inline via
            // `convert_node`). Each returned root is its own detached subtree,
            // so derive per root (the walker is root-inclusive).
            for &root in &roots {
                element_init::derive_element_components(dom, root);
            }
            roots
        }
        // Tier-2 fallback over the pristine dom; the tolerant path derives
        // inline during conversion.
        Err(elidex_html_parser_strict::TreeBuildError::Markup(_)) => {
            parse_html_fragment_checked(html, context, dom, opts)?
        }
        Err(elidex_html_parser_strict::TreeBuildError::DamagedTree) => return None,
    };
    for &root in &roots {
        dom.fire_subtree_created(root, elidex_ecs::CreationCause::FragmentParse);
    }
    Some(roots)
}

#[cfg(test)]
pub(crate) mod test_helpers;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tests_created_before_base;

#[cfg(test)]
mod tests_dispatcher_window;

#[cfg(test)]
mod tests_node_document;

#[cfg(test)]
mod tests_template_owner;

#[cfg(test)]
mod tests_markup;

#[cfg(test)]
mod tests_scripts;
