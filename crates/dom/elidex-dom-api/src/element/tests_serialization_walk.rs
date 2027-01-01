//! HTML §13.3 traversal across child lists, template contents and shadow trees.
use super::*;
use elidex_ecs::{NewNodeOwner, ShadowRootMode};
use elidex_script_session::ScriptingContext;
use std::fmt::Write as _;

fn element(dom: &mut EcsDom, name: &str) -> Entity {
    dom.create_element_ownerless_fixture(name, Attributes::default())
}

fn append(dom: &mut EcsDom, parent: Entity, name: &str) -> Entity {
    let node = element(dom, name);
    assert!(dom.append_child(parent, node));
    node
}

fn text(dom: &mut EcsDom, parent: Entity, data: &str) {
    let node = dom.create_text_ownerless_fixture(data);
    assert!(dom.append_child(parent, node));
}

fn contents(dom: &mut EcsDom, node: Entity) -> Entity {
    dom.attach_template_contents(node, NewNodeOwner::ownerless_fixture())
}

fn selected(root: Entity) -> SerializeOptions {
    SerializeOptions {
        explicit_shadow_roots: [root].into(),
        ..SerializeOptions::new(ScriptingContext::Inert)
    }
}

fn all_entries(dom: &EcsDom, root: Entity, inner: &str) {
    let outer = format!("<div>{inner}</div>");
    assert_eq!(
        serialize_inner_html(root, dom, ScriptingContext::Inert),
        inner
    );
    assert_eq!(
        serialize_inner_html_with_options(
            root,
            dom,
            &SerializeOptions::new(ScriptingContext::Inert)
        ),
        inner
    );
    assert_eq!(
        serialize_outer_html(root, dom, ScriptingContext::Inert),
        outer.as_str()
    );
    assert_eq!(
        serialize_node_to_string(root, dom, ScriptingContext::Inert),
        outer.as_str()
    );
}

const DEPTH: usize = 1024;
fn small_stack(test: fn()) {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn deep_elements_and_template_contents() {
    small_stack(|| {
        for name in ["div", "template"] {
            let mut dom = EcsDom::new();
            let root = element(&mut dom, "div");
            let mut parent = root;
            for _ in 0..DEPTH {
                let node = append(&mut dom, parent, name);
                parent = if name == "template" {
                    contents(&mut dom, node)
                } else {
                    node
                };
            }
            text(&mut dom, parent, "&");
            let inner = format!(
                "{}&amp;{}",
                format!("<{name}>").repeat(DEPTH),
                format!("</{name}>").repeat(DEPTH)
            );
            all_entries(&dom, root, &inner);
        }
    });
}

#[test]
fn deep_shadow_returns_to_each_light_tail() {
    small_stack(|| {
        let mut dom = EcsDom::new();
        let root = element(&mut dom, "div");
        let mut opts = SerializeOptions::new(ScriptingContext::Inert);
        let mut host = root;
        let mut expected = String::new();
        for depth in 0..DEPTH {
            let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
            opts.explicit_shadow_roots.insert(shadow);
            text(&mut dom, host, &depth.to_string());
            expected.push_str("<template shadowrootmode=\"open\"><div>");
            host = append(&mut dom, shadow, "div");
        }
        text(&mut dom, host, "leaf");
        expected.push_str("leaf");
        for depth in (0..DEPTH).rev() {
            write!(expected, "</div></template>{depth}").unwrap();
        }
        assert_eq!(
            serialize_inner_html_with_options(root, &dom, &opts),
            expected.as_str()
        );
        all_entries(&dom, root, "0");
    });
}

fn wide(dom: &mut EcsDom, parent: Entity, width: usize) -> String {
    let last = dom.create_text_ownerless_fixture("Z");
    assert!(dom.append_child(parent, last));
    let prefix: Vec<_> = (1..width)
        .map(|_| dom.create_text_ownerless_fixture("x"))
        .collect();
    assert!(dom.insert_children_before(parent, &prefix, Some(last)));
    "x".repeat(width - 1) + "Z"
}

#[test]
fn wide_siblings_keep_one_cursor() {
    for shadow in [false, true] {
        let mut dom = EcsDom::new();
        let node = element(&mut dom, "div");
        if shadow {
            dom.attach_shadow(node, ShadowRootMode::Open).unwrap();
        }
        // Reuse the long prefix. Each boundary has a distinct last child.
        let mut expected = wide(&mut dom, node, 9_999);
        for tail in ["", "Y", "X"] {
            if !tail.is_empty() {
                text(&mut dom, node, tail);
                expected.push_str(tail);
            }
            all_entries(&dom, node, &expected);
            let out = serialize(
                Entry::Contents(node),
                &dom,
                &Walk::html(&SerializeOptions::new(ScriptingContext::Inert)),
            );
            assert_eq!(out.peak, 1);
        }
    }
}

#[test]
fn wide_redirected_lists() {
    let mut dom = EcsDom::new();
    let host = element(&mut dom, "div");
    let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let template = append(&mut dom, host, "template");
    let fragment = contents(&mut dom, template);
    let first = wide(&mut dom, shadow, 10_001);
    let second = wide(&mut dom, fragment, 10_002);
    let expected = format!(
        "<template shadowrootmode=\"open\">{first}</template><template>{second}</template>"
    );
    assert_eq!(
        serialize_inner_html_with_options(host, &dom, &selected(shadow)),
        expected.as_str()
    );
    assert_eq!(
        serialize_inner_html(shadow, &dom, ScriptingContext::Inert),
        first.as_str()
    );
    assert_eq!(
        serialize_inner_html(template, &dom, ScriptingContext::Inert),
        second.as_str()
    );
}

#[test]
fn literal_siblings_restore_the_parent_mode() {
    let mut dom = EcsDom::new();
    let script = element(&mut dom, "script");
    text(&mut dom, script, "<");
    let span = append(&mut dom, script, "span");
    text(&mut dom, span, "&");
    text(&mut dom, script, ">");
    assert_eq!(
        serialize_inner_html(script, &dom, ScriptingContext::Inert),
        "<<span>&amp;</span>>"
    );
    assert_eq!(
        serialize_node_to_string(script, &dom, ScriptingContext::Inert),
        "<script>&lt;<span>&amp;</span>&gt;</script>"
    );
}

#[test]
fn outer_fragment_uses_fallback_children() {
    let mut dom = EcsDom::new();
    let fragment = dom.create_document_fragment_ownerless_fixture();
    text(&mut dom, fragment, "&");
    assert_eq!(
        serialize_outer_html(fragment, &dom, ScriptingContext::Inert),
        "&amp;"
    );
    assert_eq!(
        serialize_node_to_string(fragment, &dom, ScriptingContext::Inert),
        "&amp;"
    );
}

#[test]
fn shadow_template_then_light_then_sibling() {
    let mut dom = EcsDom::new();
    let root = element(&mut dom, "div");
    let host = append(&mut dom, root, "div");
    let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let template = append(&mut dom, shadow, "template");
    text(&mut dom, template, "decoy");
    let fragment = contents(&mut dom, template);
    let script = append(&mut dom, fragment, "script");
    text(&mut dom, script, "&");
    text(&mut dom, host, "&");
    append(&mut dom, root, "i");
    assert_eq!(
        serialize_inner_html_with_options(root, &dom, &selected(shadow)),
        r#"<div><template shadowrootmode="open"><template><script>&</script></template></template>&amp;</div><i></i>"#
    );
    assert_eq!(
        serialize_outer_html(host, &dom, ScriptingContext::Inert),
        "<div>&amp;</div>"
    );
}

#[test]
fn selected_empty_shadow_is_emitted_once() {
    let mut dom = EcsDom::new();
    let host = element(&mut dom, "div");
    let shadow = dom
        .attach_shadow_with_init(
            host,
            elidex_ecs::ShadowInit {
                serializable: true,
                mode: ShadowRootMode::Closed,
                ..Default::default()
            },
        )
        .unwrap();
    let mut opts = selected(shadow);
    opts.serializable_shadow_roots = true;
    assert_eq!(
        serialize_inner_html_with_options(host, &dom, &opts),
        r#"<template shadowrootmode="closed" shadowrootserializable=""></template>"#
    );
    assert_eq!(serialize_inner_html_with_options(shadow, &dom, &opts), "");
}

#[test]
fn document_leaves_and_void_resume_in_order() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let scripting = ScriptingContext::Bound {
        document: doc,
        flags: elidex_plugin::SandboxingFlagSet::unsandboxed(),
    };
    let owner = dom.node_document_for_new_nodes(doc);
    let dt = dom.create_document_type("html", "", "", owner);
    assert!(dom.append_child(doc, dt));
    let comment = dom.create_comment_with_owner("<&>", owner);
    assert!(dom.append_child(doc, comment));
    let root = append(&mut dom, doc, "div");
    let br = append(&mut dom, root, "br");
    text(&mut dom, br, "hidden");
    append(&mut dom, root, "i");
    let expected = "<!DOCTYPE html><!--<&>--><div><br><i></i></div>";
    assert_eq!(serialize_node_to_string(doc, &dom, scripting), expected);
    assert_eq!(serialize_inner_html(doc, &dom, scripting), expected);
}

#[test]
fn utf8_limit_stops_during_escape_before_next_sibling() {
    let mut dom = EcsDom::new();
    let root = element(&mut dom, "div");
    text(&mut dom, root, "😀&&");
    let opts = SerializeOptions::new(ScriptingContext::Inert);
    let expected = "😀&amp;&amp;".as_bytes();
    assert_eq!(
        serialize_html_utf8(root, &dom, &opts, expected.len()).as_deref(),
        Some(expected)
    );
    let limit = expected.len() - 1;
    assert_eq!(serialize_html_utf8(root, &dom, &opts, limit), None);
    append(&mut dom, root, "br");
    let mut out = Output {
        html: crate::serialization_sink::Utf8::new(limit),
        peak: 0,
        visited: 0,
    };
    assert!(walk_into(Entry::Contents(root), &dom, &Walk::html(&opts), &mut out).is_err());
    assert_eq!(out.visited, 1);
    assert_eq!(out.html.bytes, &expected[..limit]);
}

#[test]
fn utf8_lead_surrogate_stops_before_empty_siblings() {
    let mut dom = EcsDom::new();
    let root = element(&mut dom, "div");
    let lead = dom.create_text_ownerless_fixture(DomString::from_units(vec![0xd800]));
    assert!(dom.append_child(root, lead));
    let opts = SerializeOptions::new(ScriptingContext::Inert);
    assert_eq!(
        serialize_html_utf8(root, &dom, &opts, 3).as_deref(),
        Some("�".as_bytes())
    );
    text(&mut dom, root, "");
    text(&mut dom, root, "");
    append(&mut dom, root, "br");
    let mut out = Output {
        html: crate::serialization_sink::Utf8::new(2),
        peak: 0,
        visited: 0,
    };
    assert!(walk_into(Entry::Contents(root), &dom, &Walk::html(&opts), &mut out).is_err());
    assert!(out.html.bytes.is_empty());
    assert_eq!(out.visited, 1);
}

#[test]
fn utf8_pair_across_text_nodes_needs_four_bytes() {
    let mut dom = EcsDom::new();
    let root = element(&mut dom, "div");
    for unit in [0xd83d, 0xde00] {
        let node = dom.create_text_ownerless_fixture(DomString::from_units(vec![unit]));
        assert!(dom.append_child(root, node));
    }
    let opts = SerializeOptions::new(ScriptingContext::Inert);
    assert_eq!(serialize_html_utf8(root, &dom, &opts, 3), None);
    assert_eq!(
        serialize_html_utf8(root, &dom, &opts, 4).as_deref(),
        Some("😀".as_bytes())
    );
}
