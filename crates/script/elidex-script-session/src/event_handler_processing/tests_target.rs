//! T3 (`docs/plans/2026-10-eh-attrs-t3-target-determination.md` §6.2): unit
//! cells of *determine the target of an event handler* (WHATWG HTML §8.1.8.1)
//! at the bind pass and at an attribute change (U-T2, U-T3, U-T12), and of the
//! walker the bind pass uses (U-T9w).

use elidex_ecs::{EcsDom, Entity, Namespace, ShadowRootMode, TemplateContentsWalk};

use super::test_support::{
    append, compat, elem, entry, init_fresh, install, is_marked, page, raw, take_uncompiled, Entry,
};

/// The only child of `parent`.
fn only_child(dom: &EcsDom, parent: Entity) -> Entity {
    let children = dom.child_list_uncapped(parent);
    assert_eq!(children.len(), 1, "one child expected");
    children[0]
}

// ---- U-T2 (red, facet 4): the bind pass delivers <body onload> to the Window ----
#[test]
fn ut2_bind_delivers_body_onload_to_window() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let window = dom.create_window_root();
    let html = elem(&mut dom, "html", &[]);
    let body = elem(&mut dom, "body", &[("onload", "A")]);
    append(&mut dom, doc, html);
    append(&mut dom, html, body);
    init_fresh(&mut dom, doc, compat());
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
    let (_doc, _body) = page(&mut dom);
    let window = dom.create_window_root();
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
    install(&mut dom, compat());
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
    let parsed = elidex_html_parser::parse_html(
        "<!DOCTYPE html><html><head></head><body><svg><frameset onfocus=A></frameset></svg></body></html>",
    );
    let (mut dom, doc) = (parsed.dom, parsed.document);
    let html = dom.first_child_with_tag(doc, "html").expect("html");
    let body = dom.first_child_with_tag(html, "body").expect("body");
    let svg = only_child(&dom, body);
    let frameset = only_child(&dom, svg);
    assert_eq!(
        (
            dom.with_tag_name(frameset, |t| t.map(str::to_owned)),
            dom.namespace_of(frameset)
        ),
        (Some("frameset".to_owned()), Namespace::Svg),
        "control: the parser made an SVG frameset"
    );
    let window = dom.create_window_root();
    init_fresh(&mut dom, doc, compat());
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
    install(&mut dom, compat());
    append(&mut dom, body, frameset);
    assert_eq!(
        entry(&dom, frameset, "focus"),
        Entry::NoSource,
        "U-T12: the move writes nothing"
    );
}
