//! T3 (`docs/plans/2026-10-eh-attrs-t3-target-determination.md` §6.2): unit
//! cells of *determine the target of an event handler* (WHATWG HTML §8.1.8.1)
//! as a function (U-T1), at the bind pass and at an attribute change (U-T2 to
//! U-T4, U-T12), of the delivery by class and timing (U-T6), and of the sets
//! that creation processing walks (U-T7, U-T9; U-T9w is the walker alone).

use elidex_ecs::{
    Attributes, CloneScope, CreationCause, EcsDom, Entity, Namespace, ShadowRootMode,
    TemplateContentsWalk, MAX_ANCESTOR_DEPTH,
};
use elidex_html_parser::ParseFragmentOptions;

use super::test_support::{
    activate, append, compat, elem, entry, foreign_elem, init_fresh, install, is_marked, page, raw,
    take_uncompiled, Entry,
};
use super::tests_insertion_and_write::{REFLECTING_LITERAL, WEH_LITERAL};
use super::{
    determine_event_handler_target, process_created_subtree, process_handler_content_attributes,
    HandlerAttrsProcessed, ProcessingTiming, WINDOW_REFLECTING_BODY_ELEMENT_EVENT_HANDLER_SET,
};
use crate::EVENT_HANDLER_ATTRS;

/// The only child of `parent`.
fn only_child(dom: &EcsDom, parent: Entity) -> Entity {
    let children = dom.children(parent);
    assert_eq!(children.len(), 1, "one child expected");
    children[0]
}

// ---- U-T2 (red, facet 4): the bind pass delivers <body onload> to the Window ----
#[test]
fn ut2_bind_delivers_body_onload_to_window() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let active = activate(&mut dom, doc);
    let window = active.window;
    let html = elem(&mut dom, "html", &[]);
    let body = elem(&mut dom, "body", &[("onload", "A")]);
    append(&mut dom, doc, html);
    append(&mut dom, html, body);
    init_fresh(&mut dom, compat(), active);
    assert_eq!(
        (entry(&dom, window, "load"), entry(&dom, body, "load")),
        (raw("A"), Entry::Absent),
        "U-T2: (Window, body)"
    );
}

// ---- U-T3 (red, step 3): a body of a document that is not active has a null target ----
#[test]
fn ut3_attribute_change_in_other_document_writes_nothing() {
    let mut dom = EcsDom::new();
    let (doc, _body) = page(&mut dom);
    let active = activate(&mut dom, doc);
    let window = active.window;
    let other = dom.create_document_node();
    let html = elem(&mut dom, "html", &[]);
    let body = elem(&mut dom, "body", &[]);
    append(&mut dom, other, html);
    append(&mut dom, html, body);
    assert_eq!(
        dom.node_document(body),
        Some(other),
        "control: the body's node document is not the active document"
    );
    install(&mut dom, compat(), Some(active));
    let _ = dom.set_attribute(body, "onfocus", "A");
    assert_eq!(
        (entry(&dom, window, "focus"), entry(&dom, body, "focus")),
        (Entry::Absent, Entry::Absent),
        "U-T3: (Window, body)"
    );
}

// ---- U-T9w (guard): the walker's edges and order, on a tree no parser built ----
#[test]
fn ut9w_walker_enters_contents_and_shadow_trees_in_order() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div", &[]);
    let template = elem(&mut dom, "template", &[]);
    append(&mut dom, root, template);
    let contents =
        dom.attach_template_contents(template, dom.node_document_for_new_nodes(template));
    let first = elem(&mut dom, "p", &[]);
    append(&mut dom, contents, first);
    let nested = elem(&mut dom, "template", &[]);
    append(&mut dom, contents, nested);
    let nested_contents =
        dom.attach_template_contents(nested, dom.node_document_for_new_nodes(nested));
    let deep = elem(&mut dom, "span", &[]);
    append(&mut dom, nested_contents, deep);
    let last = elem(&mut dom, "p", &[]);
    append(&mut dom, contents, last);
    let template_child = elem(&mut dom, "i", &[]);
    append(&mut dom, template, template_child);
    let host = elem(&mut dom, "div", &[]);
    append(&mut dom, root, host);
    let light = elem(&mut dom, "b", &[]);
    append(&mut dom, host, light);
    let shadow_root = dom
        .attach_shadow(host, ShadowRootMode::Open)
        .expect("attach_shadow");
    let in_shadow = elem(&mut dom, "button", &[]);
    append(&mut dom, shadow_root, in_shadow);

    let mut visited = Vec::new();
    dom.for_each_uncapped_shadow_inclusive(root, TemplateContentsWalk::Include, &mut |e| {
        visited.push(e);
    });
    // A node, then its template contents, then its shadow tree, then its light children.
    assert_eq!(
        visited,
        [
            root,
            template,
            contents,
            first,
            nested,
            nested_contents,
            deep,
            last,
            template_child,
            host,
            shadow_root,
            in_shadow,
            light,
        ],
        "U-T9w"
    );
}

// ---- U-T12 (red, SQ-18): a foreign <frameset> of the initial document is an ordinary element ----
#[test]
fn ut12_bind_treats_svg_frameset_as_an_ordinary_element() {
    let parsed = elidex_html_parser::parse_html(elidex_html_parser::ParseDocumentOptions::PAGE,
        "<!DOCTYPE html><html><head></head><body><svg><frameset onfocus=A></frameset></svg></body></html>",
    );
    let (mut dom, doc) = (parsed.dom, parsed.document);
    let html = dom.first_child_with_tag(doc, "html").expect("html");
    let body = dom.first_child_with_tag(html, "body").expect("body");
    let svg = only_child(&dom, body);
    let frameset = only_child(&dom, svg);
    assert_eq!(
        (
            dom.classify_known_element(frameset, |_, name| name.to_owned()),
            dom.namespace_of(frameset)
        ),
        (Some("frameset".to_owned()), Namespace::Svg),
        "control: the parser made an SVG frameset"
    );
    let active = activate(&mut dom, doc);
    let window = active.window;
    init_fresh(&mut dom, compat(), active);
    assert_eq!(
        (
            entry(&dom, frameset, "focus"),
            is_marked(&dom, frameset),
            entry(&dom, window, "focus"),
        ),
        (raw("A"), true, Entry::Absent),
        "U-T12: (frameset, marked, Window) after the bind"
    );
    take_uncompiled(&mut dom, frameset, "focus");
    install(&mut dom, compat(), Some(active));
    append(&mut dom, body, frameset);
    assert_eq!(
        entry(&dom, frameset, "focus"),
        Entry::NoSource,
        "U-T12: the move writes nothing"
    );
}

/// Spawn an HTML `tag` with `attrs` whose node document is `document`, not
/// inserted.
fn owned(dom: &mut EcsDom, document: Entity, tag: &str, attrs: &[(&str, &str)]) -> Entity {
    let mut a = Attributes::default();
    for (name, value) in attrs {
        a.set(*name, *value);
    }
    let owner = dom.node_document_for_new_nodes(document);
    dom.create_element_with_owner(tag, a, owner)
}

/// The document of the contents of a `template` created in `document`.
fn inert_document(dom: &mut EcsDom, document: Entity) -> Entity {
    let template = owned(dom, document, "template", &[]);
    let contents =
        dom.attach_template_contents(template, dom.node_document_for_new_nodes(template));
    dom.node_document(contents)
        .expect("the contents have a node document")
}

// ---- U-T1 (full enumeration): name x element x node-document class ----
#[test]
fn ut1_target_table() {
    let mut dom = EcsDom::new();
    let (doc, page_body) = page(&mut dom);
    let active = activate(&mut dom, doc);
    let other = dom.create_document_node();
    let inert = inert_document(&mut dom, doc);
    assert!(inert != doc && inert != other, "control: three documents");

    // (class, the node document, whether step 3 passes); the first is connected.
    // The last class is test-built: VM-defined, counted as in the active document.
    let classes = [
        ("connected", Some(doc), true),
        ("detached", Some(doc), true),
        ("other document", Some(other), false),
        ("template contents", Some(inert), false),
        ("unresolvable", None, true),
    ];
    let kinds = [
        ("body", Namespace::Html, true),
        ("frameset", Namespace::Html, true),
        ("div", Namespace::Html, false),
        ("body", Namespace::Svg, false),
    ];
    let names = EVENT_HANDLER_ATTRS
        .iter()
        .map(|(name, _)| *name)
        .chain(WINDOW_REFLECTING_BODY_ELEMENT_EVENT_HANDLER_SET)
        .collect::<Vec<_>>();
    for (class, document, is_active) in classes {
        for (tag, namespace, step_1) in kinds {
            let el = match document {
                Some(document) => {
                    let owner = dom.node_document_for_new_nodes(document);
                    dom.create_element_ns(tag, namespace, Attributes::default(), owner)
                }
                None => foreign_elem(&mut dom, tag, namespace, &[]),
            };
            if class == "connected" {
                append(&mut dom, page_body, el);
            }
            assert_eq!(dom.node_document(el), document, "control: {class}");
            for &name in &names {
                let ctx = format!("{name} on {namespace:?} {tag}, {class}");
                // Steps 1 and 2, from the spec's lists.
                let delegates =
                    step_1 && (WEH_LITERAL.contains(&name) || REFLECTING_LITERAL.contains(&name));
                let expected = if !delegates {
                    Some(el)
                } else if is_active {
                    Some(active.window)
                } else {
                    None
                };
                assert_eq!(
                    determine_event_handler_target(&dom, el, name, Some(active)),
                    expected,
                    "{ctx}"
                );
                // No active document: only the answers of steps 1 and 2 are left.
                assert_eq!(
                    determine_event_handler_target(&dom, el, name, None),
                    (!delegates).then_some(el),
                    "no active document: {ctx}"
                );
            }
        }
    }
}

// ---- U-T4 (guard): step 3 asks for the bound document, not document_root() ----
#[test]
fn ut4_active_document_is_the_bound_one() {
    let mut dom = EcsDom::new();
    let (root, _root_body) = page(&mut dom);
    let bound = dom.create_document_node();
    assert_eq!(
        dom.document_root(),
        Some(root),
        "control: `bound` is another"
    );
    let html = elem(&mut dom, "html", &[]);
    let body = elem(&mut dom, "body", &[("onhashchange", "A")]);
    append(&mut dom, bound, html);
    append(&mut dom, html, body);
    let active = activate(&mut dom, bound);
    init_fresh(&mut dom, compat(), active);
    assert_eq!(
        (
            entry(&dom, active.window, "hashchange"),
            entry(&dom, body, "hashchange")
        ),
        (raw("A"), Entry::Absent),
        "U-T4: (Window, body)"
    );
}

// ---- U-T6 (D-T7's matrix): class x timing ----
#[test]
fn ut6_delivery_by_class_and_timing() {
    use ProcessingTiming::{Bind, Creation, HandlerWrite, Insertion};

    // (tag, namespace, name, whether the pair is Window-delegating)
    let mut pairs = vec![
        ("div", Namespace::Html, "onclick", false),
        ("body", Namespace::Html, "onclick", false),
    ];
    for name in WEH_LITERAL.into_iter().chain(REFLECTING_LITERAL) {
        pairs.push(("body", Namespace::Html, name, true));
        pairs.push(("frameset", Namespace::Html, name, true));
        pairs.push(("body", Namespace::Svg, name, false));
        pairs.push(("frameset", Namespace::Svg, name, false));
    }
    for name in REFLECTING_LITERAL {
        pairs.push(("frameset", Namespace::MathMl, name, false));
    }

    for (tag, namespace, name, delegating) in pairs {
        let event_type = &name[2..];
        // (an earlier timing, whose entries are then taken; the timing under
        // test; whether the pair, and whether the ordinary companion, is
        // delivered at the latter)
        for (earlier, timing, pair, companion) in [
            (None, Bind, true, true),
            (None, Creation, true, true),
            (None, Insertion, !delegating, true),
            (None, HandlerWrite, !delegating, true),
            (Some(Creation), Insertion, false, false),
            (Some(Creation), HandlerWrite, false, false),
            (Some(Insertion), Creation, true, true),
        ] {
            let ctx = format!("{name} on {namespace:?} {tag}, {earlier:?} then {timing:?}");
            let mut dom = EcsDom::new();
            let (doc, _body) = page(&mut dom);
            let active = activate(&mut dom, doc);
            let el = foreign_elem(
                &mut dom,
                tag,
                namespace,
                &[(name, "A"), ("onmouseover", "O")],
            );
            let (target, not_target) = if delegating {
                (active.window, el)
            } else {
                (el, active.window)
            };
            let mut before = [Entry::Absent, Entry::Absent];
            if let Some(earlier) = earlier {
                process_handler_content_attributes(&mut dom, el, compat(), earlier, Some(active));
                take_uncompiled(&mut dom, el, "mouseover");
                before[1] = Entry::NoSource;
                if entry(&dom, target, event_type) != Entry::Absent {
                    take_uncompiled(&mut dom, target, event_type);
                    before[0] = Entry::NoSource;
                }
            }
            process_handler_content_attributes(&mut dom, el, compat(), timing, Some(active));
            let [pair_before, companion_before] = before;
            assert_eq!(
                (
                    entry(&dom, target, event_type),
                    entry(&dom, el, "mouseover")
                ),
                (
                    if pair { raw("A") } else { pair_before },
                    if companion {
                        raw("O")
                    } else {
                        companion_before
                    },
                ),
                "U-T6: {ctx}"
            );
            assert_eq!(
                entry(&dom, not_target, event_type),
                Entry::Absent,
                "U-T6: the other of (element, Window): {ctx}"
            );
            assert!(is_marked(&dom, el), "U-T6: marked: {ctx}");
        }
    }
}

// ---- U-T7 (the clone walk's set) ----
#[test]
fn ut7_clone_walk_set() {
    for owner in ["active", "other document", "template contents"] {
        for scope in [CloneScope::Subtree, CloneScope::SelfOnly] {
            let ctx = format!("U-T7: {owner}, {scope:?}");
            let mut dom = EcsDom::new();
            let (doc, _body) = page(&mut dom);
            let active = activate(&mut dom, doc);
            let document = match owner {
                "active" => doc,
                "other document" => dom.create_document_node(),
                _ => inert_document(&mut dom, doc),
            };
            let d = document;

            let root = owned(&mut dom, d, "div", &[("onclick", "R")]);
            // (i) a parent wider than the cap.
            let wide = owned(&mut dom, d, "div", &[]);
            append(&mut dom, root, wide);
            let n = MAX_ANCESTOR_DEPTH + 5;
            for _ in 0..n {
                let child = owned(&mut dom, d, "span", &[("onclick", "A")]);
                append(&mut dom, wide, child);
            }
            // (ii) a shadow root.
            let shadow_root = dom
                .attach_shadow(root, ShadowRootMode::Open)
                .expect("attach_shadow");
            let in_shadow = owned(&mut dom, d, "button", &[("onclick", "A")]);
            append(&mut dom, shadow_root, in_shadow);
            // (iii) template contents, with a nested template's.
            let template = owned(&mut dom, d, "template", &[]);
            append(&mut dom, root, template);
            let contents =
                dom.attach_template_contents(template, dom.node_document_for_new_nodes(template));
            let i = dom.node_document(contents).expect("contents document");
            let in_contents = owned(&mut dom, i, "div", &[("onclick", "A")]);
            append(&mut dom, contents, in_contents);
            let contents_body = owned(&mut dom, i, "body", &[("onfocus", "B")]);
            append(&mut dom, contents, contents_body);
            let nested = owned(&mut dom, i, "template", &[]);
            append(&mut dom, contents, nested);
            let nested_contents =
                dom.attach_template_contents(nested, dom.node_document_for_new_nodes(nested));
            let in_nested = owned(&mut dom, i, "span", &[("onclick", "A")]);
            append(&mut dom, nested_contents, in_nested);
            // (iv) a name that is not the element's.
            let not_its_own = owned(&mut dom, d, "div", &[("onhashchange", "A")]);
            append(&mut dom, root, not_its_own);
            let light_body = owned(&mut dom, d, "body", &[("onfocus", "L")]);
            append(&mut dom, root, light_body);

            process_created_subtree(
                &mut dom,
                root,
                CreationCause::Clone(scope),
                compat(),
                Some(active),
            );

            let subtree = scope == CloneScope::Subtree;
            let state = |e: Entity| (is_marked(&dom, e), entry(&dom, e, "click"));
            assert_eq!(state(root), (true, raw("R")), "{ctx}: the root");
            assert_eq!(state(in_shadow), (true, raw("A")), "{ctx}: (ii)");
            let light = if subtree {
                (true, raw("A"))
            } else {
                (false, Entry::Absent)
            };
            let children = dom.children(wide);
            assert_eq!(children.len(), n, "{ctx}: control: (i)'s width");
            for child in children {
                assert_eq!(state(child), light, "{ctx}: (i)");
            }
            assert_eq!(state(in_contents), light, "{ctx}: (iii) contents");
            assert_eq!(state(in_nested), light, "{ctx}: (iii) nested contents");
            assert_eq!(
                (
                    is_marked(&dom, not_its_own),
                    entry(&dom, not_its_own, "hashchange"),
                    entry(&dom, active.window, "hashchange"),
                ),
                (false, Entry::Absent, Entry::Absent),
                "{ctx}: (iv)"
            );
            // The contents' body delivers nothing; the light one does iff its
            // node document is the active document.
            for body in [contents_body, light_body] {
                assert_eq!(entry(&dom, body, "focus"), Entry::Absent, "{ctx}: body");
            }
            let focus = if subtree && owner == "active" {
                raw("L")
            } else {
                Entry::Absent
            };
            assert_eq!(entry(&dom, active.window, "focus"), focus, "{ctx}: Window");
        }
    }
}

/// How many entities of the World are marked.
fn marked_count(dom: &EcsDom) -> usize {
    dom.world().query::<&HandlerAttrsProcessed>().iter().count()
}

// ---- U-T9 (the fragment walk's set), on both parser tiers ----
#[test]
fn ut9_fragment_walk_set() {
    let n = MAX_ANCESTOR_DEPTH + 5;
    let conforming = format!(
        "<div>{}</div>\
         <template><div onclick=\"A\"></div><template><span onclick=\"A\"></span></template></template>\
         <section><div><template shadowrootmode=\"open\"><button onclick=\"A\"></button>\
         <template><i onclick=\"A\"></i></template></template></div></section>\
         <p id=\"x\"></p>",
        "<b onclick=\"A\"></b>".repeat(n),
    );
    // A stray end tag is a parse error that creates nothing.
    let recovered = format!("{conforming}</b>");
    for (tier, markup, strict) in [("strict", conforming, true), ("tolerant", recovered, false)] {
        let document = format!(
            "<!DOCTYPE html><html><head><title>t</title></head><body>{markup}</body></html>"
        );
        assert_eq!(
            elidex_html_parser::parse_strict(
                elidex_html_parser::ParseDocumentOptions::PAGE,
                document.as_str()
            )
            .is_ok(),
            strict,
            "control: {tier}: the strict parser accepts the markup or not"
        );
        let mut dom = EcsDom::new();
        let (doc, body) = page(&mut dom);
        let active = activate(&mut dom, doc);
        let context = owned(&mut dom, doc, "div", &[]);
        append(&mut dom, body, context);
        let options = ParseFragmentOptions {
            allow_declarative_shadow: true,
            ..ParseFragmentOptions::new(false)
        };
        let roots = elidex_html_parser::parse_fragment_progressive_checked(
            markup.as_str(),
            context,
            &mut dom,
            options,
        )
        .expect("the fragment parses");

        // Step 1: what the parser attached, before any walk of T3's.
        let contents_children = |dom: &EcsDom, template: Entity, count: usize, what: &str| {
            let contents = dom
                .template_contents_fragment(template)
                .unwrap_or_else(|| panic!("{tier}: step 1: {what} has contents"));
            let children = dom.children(contents);
            assert_eq!(children.len(), count, "{tier}: step 1: {what}");
            children
        };
        assert_eq!(roots.len(), 4, "{tier}: step 1: the returned roots");
        let wide = dom.children(roots[0]);
        assert_eq!(wide.len(), n, "{tier}: step 1: (i)");
        let outer = contents_children(&dom, roots[1], 2, "(ii)'s template");
        let inner = contents_children(&dom, outer[1], 1, "(ii)'s nested template");
        let host = only_child(&dom, roots[2]);
        let shadow_root = dom
            .get_shadow_root(host)
            .unwrap_or_else(|| panic!("{tier}: step 1: (iii)'s host has a shadow root"));
        let in_shadow = dom.children(shadow_root);
        assert_eq!(in_shadow.len(), 2, "{tier}: step 1: (iii)'s shadow root");
        let shadow_contents = contents_children(&dom, in_shadow[1], 1, "(iii)'s template");

        // Step 2: the set.
        assert_eq!(marked_count(&dom), 0, "control: {tier}: nothing marked yet");
        for &root in &roots {
            process_created_subtree(
                &mut dom,
                root,
                CreationCause::FragmentParse,
                compat(),
                Some(active),
            );
        }
        let mut expected = wide;
        expected.extend([outer[0], inner[0], in_shadow[0], shadow_contents[0]]);
        for &e in &expected {
            assert_eq!(
                (is_marked(&dom, e), entry(&dom, e, "click")),
                (true, raw("A")),
                "{tier}: step 2: {:?}",
                dom.classify_known_element(e, |_, name| name.to_owned())
            );
        }
        assert_eq!(
            marked_count(&dom),
            n + 4,
            "{tier}: step 2: no other element"
        );
        for e in [roots[0], roots[1], roots[2], roots[3], host] {
            assert!(!is_marked(&dom, e), "{tier}: (iv)");
        }
    }
}

// ---- U-T9 (v): a fragment-parsed <body> targets the Window of its context's document ----
#[test]
fn ut9_v_fragment_body_follows_the_context_document() {
    for owner in ["active", "other document", "template contents"] {
        let mut dom = EcsDom::new();
        let (doc, _body) = page(&mut dom);
        let active = activate(&mut dom, doc);
        let document = match owner {
            "active" => doc,
            "other document" => dom.create_document_node(),
            _ => inert_document(&mut dom, doc),
        };
        let context = owned(&mut dom, document, "html", &[]);
        let roots = elidex_html_parser::parse_fragment_progressive_checked(
            "<body onfocus=\"B\" onhashchange=\"C\">",
            context,
            &mut dom,
            ParseFragmentOptions::new(false),
        )
        .expect("the fragment parses");
        let body = *roots.last().expect("a root");
        assert_eq!(
            dom.classify_known_element(body, |_, name| name.to_owned())
                .as_deref(),
            Some("body"),
            "control: {owner}"
        );
        assert_eq!(dom.node_document(body), Some(document), "control: {owner}");
        for &root in &roots {
            process_created_subtree(
                &mut dom,
                root,
                CreationCause::FragmentParse,
                compat(),
                Some(active),
            );
        }
        let on_window = if owner == "active" {
            (raw("B"), raw("C"))
        } else {
            (Entry::Absent, Entry::Absent)
        };
        let entries = |e: Entity| (entry(&dom, e, "focus"), entry(&dom, e, "hashchange"));
        assert_eq!(
            entries(active.window),
            on_window,
            "U-T9 (v): {owner}: Window"
        );
        assert_eq!(
            entries(body),
            (Entry::Absent, Entry::Absent),
            "U-T9 (v): {owner}: body"
        );
    }
}

#[test]
fn uppercase_html_names_do_not_delegate_to_window() {
    let mut dom = EcsDom::new();
    for local in ["BODY", "FRAMESET"] {
        let node = dom.create_element_ownerless_fixture(local, Attributes::default());
        assert!(!super::is_body_or_frameset(&dom, node));
    }
}
