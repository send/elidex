//! `RcDom` → `EcsDom` conversion.
//!
//! Two-pass approach: html5ever parses into `RcDom`, then this module
//! walks the tree and builds an ECS DOM.

use elidex_ecs::{Attributes, EcsDom, Entity, Namespace, NewNodeOwner};
use html5ever::ns;
use markup5ever_rcdom::{Handle, NodeData};

use elidex_html_parser_strict::{ParseFragmentOptions, ParseResult, ParseTier, ParsedScripts};

use crate::element_init::attach_derived;
use crate::recover::{Converted, Tree};
use crate::Transport;

pub(crate) fn convert_document(
    options: crate::ParseDocumentOptions,
    tree: Tree,
    mode: Transport,
) -> ParseResult {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let scripts = convert_into(options, &tree, mode, &mut dom, document);
    let errors = tree
        .rc_dom
        .errors
        .into_inner()
        .into_iter()
        .map(|e| e.to_string())
        .collect();
    ParseResult {
        dom,
        document,
        scripts: scripts.into_elements(),
        errors,
        encoding: None,
        // The tolerant html5ever backend is the §11.3 Tier-2 rule-based
        // recovery handler, so every tree it produces is `Recovered` —
        // independent of whether recovery rules actually fired (see
        // `ParseTier`). `parse_progressive` returns this verbatim on the
        // strict-parse-error fallback path.
        tier: ParseTier::Recovered,
    }
}

pub(crate) fn convert_into(
    options: crate::ParseDocumentOptions,
    tree: &Tree,
    mode: Transport,
    dom: &mut EcsDom,
    document: Entity,
) -> ParsedScripts {
    let mut converted = Converted::of_document(tree);
    convert_children(
        &tree.rc_dom.document,
        document,
        dom,
        ParseFragmentOptions {
            allow_declarative_shadow: options.allow_declarative_shadow,
            ..ParseFragmentOptions::new(!options.scripting_enabled)
        },
        mode,
        &mut converted,
    );
    converted.mark_before_base(dom, document);
    let mut scripts = ParsedScripts::of_document(document);
    converted.report(tree, dom, &mut scripts);
    scripts
}

/// Convert children under their real parent, including declarative shadow
/// templates when allowed (HTML §13.2.6.4.4).
pub(crate) fn convert_children(
    rc_handle: &Handle,
    parent: Entity,
    dom: &mut EcsDom,
    opts: ParseFragmentOptions,
    transport: Transport,
    converted: &mut Converted,
) {
    walk(rc_handle, parent, dom, opts, transport, converted, false);
}

/// Convert the **top-level** fragment children under the synthetic `<html>`
/// `root`. This loop is the tolerant encoding of hostIsRoot.
///
/// The template start tag (§13.2.6.4.4) takes declarativeShadowHostElement to
/// be the *current node*, with the note: "This is not the adjusted current
/// node, so that in the fragment case a top-level template element never
/// attaches a shadow root to the parser's fragment context element." A
/// top-level node's current node is the synthetic root, so hostIsRoot (the
/// fragment root also has a redirection-map entry) is true and the "Keep"
/// branch inserts a regular template. So no top-level `<template
/// shadowrootmode>` attaches anything: every child is converted and appended
/// to `root`, and the context element is never touched. Nested templates
/// have a real parent and can attach there.
pub(crate) fn convert_fragment_top_level(
    rc_handle: &Handle,
    root: Entity,
    dom: &mut EcsDom,
    opts: ParseFragmentOptions,
    transport: Transport,
    converted: &mut Converted,
) {
    walk(rc_handle, root, dom, opts, transport, converted, true);
}

/// One cursor per open parent. A template's destination is its content
/// fragment, while the node to append when that fragment is filled is the
/// template itself. A shadow root is already attached to its host.
struct Frame {
    source: Handle,
    parent: Entity,
    owner: NewNodeOwner,
    next: usize,
    append: Option<Entity>,
}

impl Frame {
    fn new(dom: &EcsDom, source: Handle, parent: Entity, append: Option<Entity>) -> Self {
        Self {
            source,
            parent,
            owner: dom.node_document_for_new_nodes(parent),
            next: 0,
            append,
        }
    }

    fn next_child(&mut self) -> Option<Handle> {
        let child = self.source.children.borrow().get(self.next)?.clone();
        self.next += 1;
        Some(child)
    }
}

fn walk(
    source: &Handle,
    root: Entity,
    dom: &mut EcsDom,
    opts: ParseFragmentOptions,
    transport: Transport,
    converted: &mut Converted,
    fragment: bool,
) {
    let mut stack = vec![Frame::new(dom, source.clone(), root, None)];
    while let Some(frame) = stack.last_mut() {
        let parent = frame.parent;
        let Some(child) = frame.next_child() else {
            let append = frame.append;
            stack.pop();
            if let (Some(node), Some(outer)) = (append, stack.last()) {
                append_converted(dom, outer.parent, node);
            }
            continue;
        };
        // HTML §13.2.6.4.4: only the synthetic fragment root is excluded.
        if opts.allow_declarative_shadow && !(fragment && parent == root) {
            if let Some(shadow) = try_attach_declarative_shadow(&child, parent, dom) {
                if let Some(contents) = template_source(&child) {
                    stack.push(Frame::new(dom, contents, shadow, None));
                }
                continue;
            }
        }
        let Some(entity) = convert_node(&child, frame.owner, dom, transport, converted) else {
            continue;
        };
        // HTML §4.12.3. This includes templates whose shadow attachment
        // was rejected. Foreign elements named template use ordinary children.
        if is_html_template(&child) {
            let owner = dom.node_document_for_new_nodes(entity);
            let contents = dom.attach_template_contents(entity, owner);
            if let Some(source) = template_source(&child) {
                stack.push(Frame::new(dom, source, contents, Some(entity)));
                continue;
            }
        } else if !child.children.borrow().is_empty() {
            stack.push(Frame::new(dom, child, entity, Some(entity)));
            continue;
        }
        append_converted(dom, parent, entity);
    }
}

fn append_converted(dom: &mut EcsDom, parent: Entity, node: Entity) {
    let ok = dom.append_child(parent, node);
    debug_assert!(ok, "append_child failed during RcDom conversion");
}

// HTML §13.2.6.5: a foreign element named template is ordinary content.
fn is_html_template(handle: &Handle) -> bool {
    matches!(&handle.data, NodeData::Element { name, .. }
        if name.ns == ns!(html) && name.local.as_str() == "template")
}

fn template_source(handle: &Handle) -> Option<Handle> {
    match &handle.data {
        NodeData::Element {
            template_contents, ..
        } => template_contents.borrow().clone(),
        _ => None,
    }
}

/// HTML §4.12.3. A rejected attachment leaves an ordinary template.
fn try_attach_declarative_shadow(
    rc_handle: &Handle,
    parent: Entity,
    dom: &mut EcsDom,
) -> Option<Entity> {
    let NodeData::Element { attrs, .. } = &rc_handle.data else {
        return None;
    };
    if !is_html_template(rc_handle) {
        return None;
    }
    let attrs = attrs.borrow();
    let init = elidex_html_parser_strict::shadow_init_from_attrs(|key| {
        attrs
            .iter()
            .find(|a| a.name.ns == ns!() && a.name.local.as_str() == key)
            .map(|a| a.value.as_ref())
    })?;
    drop(attrs);
    let shadow_root = dom.attach_shadow_with_init(parent, init).ok()?;
    dom.mark_shadow_declarative(shadow_root);
    Some(shadow_root)
}

/// Build the tag name and attribute set from an element handle.
///
/// Returns `(tag, namespace, attributes)`. The namespace is read from the
/// html5ever [`QualName`](html5ever::QualName) so foreign (SVG / MathML)
/// content is created with the correct [`Namespace`] component — without it
/// `EcsDom::namespace_of` would default every node to HTML, defeating the
/// HTML-namespace guard in `element_init::attach_derived` (a `<svg><my-foo>`
/// would wrongly receive `CustomElementState`).
///
/// Derived components (CustomElementState / IframeData) are attached by
/// `element_init::attach_derived`, invoked per-node from
/// [`convert_node`] at creation time (shared with the strict Tier-1 backend's
/// derivation logic).
fn build_element_data(
    handle: &Handle,
    transport: Transport,
) -> Option<(String, Namespace, Attributes)> {
    let NodeData::Element { name, attrs, .. } = &handle.data else {
        return None;
    };
    let tag = transport.project(name.local.as_str()).into_owned();
    let namespace = if name.ns == ns!(svg) {
        Namespace::Svg
    } else if name.ns == ns!(mathml) {
        Namespace::MathMl
    } else {
        // ns!(html) and any unexpected namespace map to HTML.
        Namespace::Html
    };
    let mut attributes = Attributes::default();
    let attrs = attrs.borrow();
    // Decode each completed field after tokenizer duplicate removal and
    // foreign adjustment. The ECS stores the qualified name, as the strict
    // parser does: `href` and `xlink:href` are two attributes.
    for attr in attrs.iter() {
        let local = attr.name.local.as_str();
        let name = match attr.name.prefix.as_deref() {
            None | Some("") => transport.text(local),
            Some(prefix) => transport.text(&format!("{prefix}:{local}")),
        };
        attributes.set(name, transport.text(&attr.value));
    }
    Some((tag, namespace, attributes))
}

/// Convert one `RcDom` node, created on behalf of its converted
/// parent, which exists before it (the conversion is bottom-up: the caller
/// links the node once its children are complete). HTML §13.2.6.1
/// (`#creating-and-inserting-nodes`) *create an element for the token* step
/// 6: the node document is targetParent's, and for an RcDom conversion the
/// target parent is the converted parent (html5ever has already placed each
/// node); [`EcsDom::node_document_for_new_nodes`] resolves it (the fragment
/// root redirects to the context's document). The caller resolves it once
/// per parent and passes it as `owner`.
fn convert_node(
    handle: &Handle,
    owner: NewNodeOwner,
    dom: &mut EcsDom,
    transport: Transport,
    converted: &mut Converted,
) -> Option<Entity> {
    match &handle.data {
        NodeData::Element { .. } => {
            let (tag, namespace, attributes) = build_element_data(handle, transport)?;
            // `create_element_ns` attaches a `Namespace` component only for
            // non-HTML namespaces (HTML stays component-free), so the foreign
            // guard in `attach_derived` sees the real namespace.
            let entity = dom.create_element_ns(&tag, namespace, attributes, owner);
            // Attach derived components at creation time — BEFORE the element
            // is appended anywhere — so the tolerant backend's output always
            // carries `CustomElementState` / `IframeData` whether it feeds
            // whole-document conversion (`convert_document`) or the fragment
            // path (`walk` under a synthetic root, e.g.
            // `innerHTML`). The fragment build is dispatch-suppressed and
            // returns DETACHED nodes, so deriving here guarantees the
            // components are present when the *caller* later places those nodes
            // and the placement `MutationEvent::Insert` fires (the
            // CustomElementReactionConsumer reads them then). Per-node creation
            // also covers declarative-shadow content, which no root-list walk
            // would reach. The strict Tier-1 backend instead derives per
            // returned root in `parse_fragment_progressive` / per document in
            // `parse_strict` (it is DOM-semantics-free and cannot reach this
            // crate's deps). All paths share the one `attach_derived` impl.
            attach_derived(dom, entity);
            converted.converted(dom, handle, entity);
            Some(entity)
        }
        NodeData::Text { contents } => {
            let text = transport.text(&contents.borrow());
            // Preserve whitespace-only text nodes: html5ever already places inter-element
            // whitespace per WHATWG HTML §13.2.6 (framing whitespace it drops itself).
            // Dropping whitespace-only nodes here was an elidex-specific over-deletion that
            // diverged the tolerant path from the strict backend (§11.3 whitespace unify).
            // The residual empty-string ("") drop keeps the two backends aligned: the strict
            // parser inserts characters one at a time and so never creates a zero-length text
            // node either, so dropping one here matches it (this is not a whitespace strip).
            if text.is_empty() {
                return None;
            }
            Some(dom.create_text_with_owner(text, owner))
        }
        NodeData::Comment { contents } => {
            let data = transport.text(contents);
            Some(dom.create_comment_with_owner(data, owner))
        }
        NodeData::Doctype {
            name,
            public_id,
            system_id,
        } => {
            let entity = dom.create_document_type(
                transport.project(name).into_owned(),
                transport.project(public_id).into_owned(),
                transport.project(system_id).into_owned(),
                owner,
            );
            Some(entity)
        }
        // ProcessingInstruction, Document — skip
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::{child_text, find_tag};
    use crate::{parse_html, parse_strict};
    use elidex_ecs::InlineStyle;

    /// Serialize a subtree (tag + sorted attrs + text, recursively) into a
    /// tier-independent string for the cross-tier parity AC.
    fn serialize_subtree(dom: &EcsDom, entity: Entity, out: &mut String) {
        use std::fmt::Write as _;
        if dom
            .classify_known_element(entity, |_, local| {
                out.push('<');
                out.push_str(local);
            })
            .is_some()
        {
            let mut attrs: Vec<(String, String)> = dom
                .world()
                .get::<&elidex_ecs::Attributes>(entity)
                .map(|a| {
                    a.iter()
                        .map(|(k, v)| {
                            (
                                k.as_scalar().expect("scalar fixture").to_owned(),
                                v.as_scalar().expect("scalar fixture").to_owned(),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            attrs.sort();
            for (k, v) in attrs {
                let _ = write!(out, " {k}=\"{v}\"");
            }
            out.push('>');
            for child in dom.children(entity) {
                serialize_subtree(dom, child, out);
            }
            out.push_str("</>");
        } else if let Ok(tc) = dom.world().get::<&elidex_ecs::TextContent>(entity) {
            let _ = write!(out, "\"{}\"", tc.0.to_scalar());
        }
    }

    #[test]
    fn basic_div_with_text() {
        let result = parse_html(crate::ParseDocumentOptions::PAGE, "<div>Hello</div>");
        let dom = &result.dom;
        let doc = result.document;

        // document → html → body → div → text("Hello")
        let html = find_tag(dom, doc, "html").expect("html");
        let body = find_tag(dom, html, "body").expect("body");
        let div = find_tag(dom, body, "div").expect("div");
        assert_eq!(child_text(dom, div), "Hello");
    }

    #[test]
    fn conversion_preserves_nested_contents_and_following_siblings() {
        const DEPTH: usize = 1024;
        let nested = format!("{}end{}", "<div>".repeat(DEPTH), "</div>".repeat(DEPTH));
        let result = parse_html(
            crate::ParseDocumentOptions::PAGE,
            &format!("<body>before<template><span>first</span>{nested}<i>last</i></template>after"),
        );
        let dom = &result.dom;
        let body = find_tag(dom, result.document, "body").unwrap();
        let children = dom.children(body);
        assert_eq!(children.len(), 3);
        assert_eq!(child_text(dom, body), "beforeafter");
        let fragment = dom.template_contents_fragment(children[1]).unwrap();
        let contents = dom.children(fragment);
        assert_eq!(contents.len(), 3);
        assert_eq!(child_text(dom, contents[0]), "first");
        assert_eq!(child_text(dom, contents[2]), "last");
        let mut node = contents[1];
        for _ in 1..DEPTH {
            let children = dom.children(node);
            assert_eq!(children.len(), 1);
            node = children[0];
            assert!(dom.matches_element_name(node, elidex_ecs::ElementNameQuery::Html("div")));
        }
        assert_eq!(child_text(dom, node), "end");
    }

    #[test]
    fn conversion_resumes_after_shadow_and_template_contents() {
        let result = parse_html(crate::ParseDocumentOptions::PAGE,
            "<div>before<template shadowrootmode=open><template>inner</template>tail</template>after</div>",
        );
        let dom = &result.dom;
        let host = find_tag(dom, result.document, "div").unwrap();
        assert_eq!(child_text(dom, host), "beforeafter");
        let shadow = dom.get_shadow_root(host).unwrap();
        let template = find_tag(dom, shadow, "template").unwrap();
        assert_eq!(child_text(dom, shadow), "tail");
        assert_eq!(
            child_text(dom, dom.template_contents_fragment(template).unwrap()),
            "inner"
        );
    }

    #[test]
    fn nested_elements() {
        let result = parse_html(
            crate::ParseDocumentOptions::PAGE,
            "<div><p><span>text</span></p></div>",
        );
        let dom = &result.dom;
        let doc = result.document;

        let html = find_tag(dom, doc, "html").expect("html");
        let body = find_tag(dom, html, "body").expect("body");
        let div = find_tag(dom, body, "div").expect("div");
        let p = find_tag(dom, div, "p").expect("p");
        let span = find_tag(dom, p, "span").expect("span");
        assert_eq!(child_text(dom, span), "text");
    }

    #[test]
    fn attributes_preserved() {
        let result = parse_html(
            crate::ParseDocumentOptions::PAGE,
            r#"<a href="https://example.com" class="link">text</a>"#,
        );
        let dom = &result.dom;
        let doc = result.document;

        let a = find_tag(dom, doc, "a").expect("a");
        let attrs = dom.world().get::<&Attributes>(a).unwrap();
        assert_eq!(attrs.get("href"), Some(&"https://example.com".into()));
        assert_eq!(attrs.get("class"), Some(&"link".into()));
    }

    #[test]
    fn inline_style_parsed() {
        let result = parse_html(
            crate::ParseDocumentOptions::PAGE,
            r#"<div style="color: red; margin: 10px"></div>"#,
        );
        let dom = &result.dom;
        let doc = result.document;

        let div = find_tag(dom, doc, "div").expect("div");
        // The parser does NOT attach `InlineStyle` — the style attribute
        // is preserved verbatim (the cascade reads it directly; the CSSOM
        // `InlineStyle` component materializes lazily in elidex-dom-api on
        // first `el.style.*` access).
        assert!(
            dom.world().get::<&InlineStyle>(div).is_err(),
            "InlineStyle must not be attached at parse time"
        );
        let attrs = dom.world().get::<&Attributes>(div).unwrap();
        assert_eq!(attrs.get("style"), Some(&"color: red; margin: 10px".into()));
    }

    #[test]
    fn implicit_elements_created() {
        // html5ever auto-generates html/head/body
        let result = parse_html(crate::ParseDocumentOptions::PAGE, "<p>Hello</p>");
        let dom = &result.dom;
        let doc = result.document;

        let html = find_tag(dom, doc, "html").expect("html");
        let head = find_tag(dom, html, "head").expect("head");
        let body = find_tag(dom, html, "body").expect("body");
        assert!(dom.contains(head));
        assert!(dom.contains(body));
        let p = find_tag(dom, body, "p").expect("p");
        assert_eq!(child_text(dom, p), "Hello");
    }

    #[test]
    fn text_only_document() {
        let result = parse_html(crate::ParseDocumentOptions::PAGE, "Hello World");
        let dom = &result.dom;
        let doc = result.document;

        let html = find_tag(dom, doc, "html").expect("html");
        let body = find_tag(dom, html, "body").expect("body");
        assert_eq!(child_text(dom, body), "Hello World");
    }

    #[test]
    fn img_no_parser_presentational_hints() {
        // Presentational hints are now handled by elidex-dom-compat, not the parser.
        let result = parse_html(
            crate::ParseDocumentOptions::PAGE,
            r#"<img width="100" height="50">"#,
        );
        let dom = &result.dom;
        let doc = result.document;

        let img = find_tag(dom, doc, "img").expect("img");
        // No InlineStyle from parser — hints are generated by compat layer during cascade.
        assert!(dom.world().get::<&InlineStyle>(img).is_err());
        // Attributes are still preserved.
        let attrs = dom.world().get::<&Attributes>(img).unwrap();
        assert_eq!(attrs.get("width"), Some(&"100".into()));
        assert_eq!(attrs.get("height"), Some(&"50".into()));
    }

    #[test]
    fn empty_document() {
        let result = parse_html(crate::ParseDocumentOptions::PAGE, "");
        let dom = &result.dom;
        let doc = result.document;

        // html5ever generates html/head/body even for empty input
        let html = find_tag(dom, doc, "html").expect("html");
        assert!(find_tag(dom, html, "head").is_some());
        assert!(find_tag(dom, html, "body").is_some());
    }

    #[test]
    fn parse_errors_collected() {
        let result = parse_html(crate::ParseDocumentOptions::PAGE, "<div><span></div>");
        assert!(!result.errors.is_empty());
    }

    #[test]
    fn multiple_children() {
        let result = parse_html(
            crate::ParseDocumentOptions::PAGE,
            "<div><p>A</p><p>B</p><p>C</p></div>",
        );
        let dom = &result.dom;
        let doc = result.document;

        let div = find_tag(dom, doc, "div").expect("div");
        let children = dom.children(div);
        // All 3 children should be <p> elements
        assert_eq!(children.len(), 3);
        for child in &children {
            assert!(dom.matches_element_name(*child, elidex_ecs::ElementNameQuery::Html("p")));
        }
        assert_eq!(child_text(dom, children[0]), "A");
        assert_eq!(child_text(dom, children[1]), "B");
        assert_eq!(child_text(dom, children[2]), "C");
    }

    #[test]
    fn comments_preserved() {
        let result = parse_html(
            crate::ParseDocumentOptions::PAGE,
            "<div><!-- comment -->text</div>",
        );
        let dom = &result.dom;
        let doc = result.document;

        let div = find_tag(dom, doc, "div").expect("div");
        let children = dom.children(div);
        // Comment node + text node
        assert_eq!(children.len(), 2);
        // First child is the comment
        let comment = children[0];
        let comment_data = dom
            .world()
            .get::<&elidex_ecs::CommentData>(comment)
            .unwrap();
        assert_eq!(comment_data.0, " comment ");
        // Second child is text
        let tc = dom
            .world()
            .get::<&elidex_ecs::TextContent>(children[1])
            .unwrap();
        assert_eq!(tc.0, "text");
    }

    #[test]
    fn doctype_preserved() {
        let result = parse_html(
            crate::ParseDocumentOptions::PAGE,
            "<!DOCTYPE html><html><body>test</body></html>",
        );
        let dom = &result.dom;
        let doc = result.document;

        // First child of document should be the doctype
        let children = dom.children(doc);
        let doctype = children
            .iter()
            .find(|&&e| dom.node_kind(e) == Some(elidex_ecs::NodeKind::DocumentType))
            .expect("should have doctype");
        let dt = dom
            .world()
            .get::<&elidex_ecs::DocTypeData>(*doctype)
            .unwrap();
        assert_eq!(dt.name, "html");
    }

    #[test]
    fn doctype_before_html() {
        let result = parse_html(
            crate::ParseDocumentOptions::PAGE,
            "<!DOCTYPE html><html><body></body></html>",
        );
        let dom = &result.dom;
        let doc = result.document;

        let children = dom.children(doc);
        // Doctype should come before html element
        assert!(children.len() >= 2);
        let first_kind = dom.node_kind(children[0]);
        assert_eq!(first_kind, Some(elidex_ecs::NodeKind::DocumentType));
    }

    #[test]
    fn style_attribute_also_in_attributes() {
        let result = parse_html(
            crate::ParseDocumentOptions::PAGE,
            r#"<div style="color: red"></div>"#,
        );
        let dom = &result.dom;
        let doc = result.document;

        let div = find_tag(dom, doc, "div").expect("div");
        // style attribute preserved verbatim in Attributes; no eager
        // `InlineStyle` component (lazy CSSOM materialization).
        let attrs = dom.world().get::<&Attributes>(div).unwrap();
        assert_eq!(attrs.get("style"), Some(&"color: red".into()));
        assert!(dom.world().get::<&InlineStyle>(div).is_err());
    }

    #[test]
    fn inline_style_preserved_on_img() {
        // The inline style attribute is preserved verbatim; the cascade
        // reads it (presentational-hint override is handled by cascade
        // priority in elidex-dom-compat). No eager `InlineStyle`.
        let result = parse_html(
            crate::ParseDocumentOptions::PAGE,
            r#"<img width="100" style="width: 200px">"#,
        );
        let dom = &result.dom;
        let doc = result.document;

        let img = find_tag(dom, doc, "img").expect("img");
        let attrs = dom.world().get::<&Attributes>(img).unwrap();
        assert_eq!(attrs.get("style"), Some(&"width: 200px".into()));
        assert!(dom.world().get::<&InlineStyle>(img).is_err());
    }

    // HTML §4.12.3: `<template>` content routes into the detached content
    // fragment, not the template's light children (previously the tolerant
    // tier dropped it entirely — html5ever stores template children in
    // `template_contents`, which `convert_children` never read for ordinary
    // templates).
    #[test]
    fn template_content_routed_to_fragment() {
        let result = parse_html(
            crate::ParseDocumentOptions::PAGE,
            "<template><div>x</div></template>",
        );
        let dom = &result.dom;
        let doc = result.document;

        let template = find_tag(dom, doc, "template").expect("template");
        // The template element has NO light children — content is detached.
        assert_eq!(
            dom.children(template).len(),
            0,
            "template content must not be light children of the template element"
        );
        // The content lives in the associated fragment.
        let fragment = dom
            .template_contents_fragment(template)
            .expect("template must have a content fragment");
        let frag_children = dom.children(fragment);
        assert_eq!(frag_children.len(), 1, "one child <div> in the fragment");
        let div = frag_children[0];
        assert!(dom.matches_element_name(div, elidex_ecs::ElementNameQuery::Html("div")));
        assert_eq!(child_text(dom, div), "x");
    }

    #[test]
    fn nested_template_content_routed_to_inner_fragment() {
        // A `<template>` inside another template's content gets its own
        // fragment; the deepest `<span>` lives two fragments down.
        let result = parse_html(
            crate::ParseDocumentOptions::PAGE,
            "<template><template><span>y</span></template></template>",
        );
        let dom = &result.dom;
        let doc = result.document;

        let outer = find_tag(dom, doc, "template").expect("outer template");
        let outer_frag = dom
            .template_contents_fragment(outer)
            .expect("outer content fragment");
        let inner = dom.children(outer_frag);
        assert_eq!(inner.len(), 1);
        let inner = inner[0];
        assert!(
            dom.matches_element_name(inner, elidex_ecs::ElementNameQuery::Html("template")),
            "inner is a <template>"
        );
        let inner_frag = dom
            .template_contents_fragment(inner)
            .expect("inner content fragment");
        let span = dom.children(inner_frag);
        assert_eq!(span.len(), 1);
        assert!(dom.matches_element_name(span[0], elidex_ecs::ElementNameQuery::Html("span")));
        assert_eq!(child_text(dom, span[0]), "y");
    }

    // §10.8 cross-tier parity AC (the load-bearing One-issue-one-way
    // invariant): the SAME `<template>` markup yields structurally identical
    // content-fragment subtrees under the strict (Tier-1) and tolerant
    // (Tier-2) backends — both route through the one `attach_template_contents`
    // helper, differing only in redirect plumbing.
    #[test]
    fn template_content_strict_tolerant_parity() {
        // Strict (Tier-1) requires a doctype; tolerant accepts it too, so the
        // same input drives both backends.
        let html = "<!DOCTYPE html><template><div class=\"a\" id=\"d\">x</div><p>y</p></template>";

        let tolerant = parse_html(crate::ParseDocumentOptions::PAGE, html);
        let strict = parse_strict(crate::ParseDocumentOptions::PAGE, html).expect("strict parse");

        let frag_serialized = |result: &ParseResult| {
            let dom = &result.dom;
            let template = find_tag(dom, result.document, "template").expect("template present");
            let fragment = dom
                .template_contents_fragment(template)
                .expect("content fragment present");
            let mut out = String::new();
            for child in dom.children(fragment) {
                serialize_subtree(dom, child, &mut out);
            }
            out
        };

        let tolerant_tree = frag_serialized(&tolerant);
        let strict_tree = frag_serialized(&strict);
        assert_eq!(
            tolerant_tree, strict_tree,
            "strict and tolerant template content fragments must be structurally identical"
        );
        assert_eq!(strict_tree, "<div class=\"a\" id=\"d\">\"x\"</><p>\"y\"</>");
    }

    #[test]
    fn foreign_template_cannot_attach_declarative_shadow_to_html_host() {
        use html5ever::{Attribute, QualName};
        // Isolate the template check from the separate host namespace check.
        let sink = markup5ever_rcdom::RcDom::default();
        let template = html5ever::tree_builder::create_element(
            &sink,
            QualName::new(None, ns!(svg), "template".into()),
            vec![Attribute {
                name: QualName::new(None, ns!(), "shadowrootmode".into()),
                value: "open".into(),
            }],
        );
        let mut dom = EcsDom::new();
        let host = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(try_attach_declarative_shadow(&template, host, &mut dom).is_none());
        assert!(dom.get_shadow_root(host).is_none());
    }
}
