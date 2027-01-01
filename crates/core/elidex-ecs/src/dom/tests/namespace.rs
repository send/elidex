//! Element-namespace tracking: `Namespace` component, `create_element_ns`,
//! `namespace_of`, the reworked `is_html_namespace`, and the
//! HTML-namespace-restricted `is_base_element` predicate.

use super::*;

#[test]
fn plain_element_is_html_namespace() {
    let mut dom = EcsDom::new();
    let div = elem(&mut dom, "div");
    assert_eq!(dom.namespace_of(div), Namespace::Html);
    assert!(dom.is_html_namespace(div));
}

#[test]
fn html_elements_carry_no_namespace_component() {
    // The component is sparse: HTML elements (the default) must NOT carry
    // a `Namespace` component, so `create_element_ownerless_fixture` is
    // unchanged.
    let mut dom = EcsDom::new();
    let div = elem(&mut dom, "div");
    assert!(
        dom.world().get::<&Namespace>(div).is_err(),
        "HTML element should have no Namespace component (absent ⇒ Html)"
    );
}

#[test]
fn create_element_ns_svg() {
    let mut dom = EcsDom::new();
    let svg = dom.create_element_ns(
        "svg",
        Namespace::Svg,
        Attributes::default(),
        NewNodeOwner::NONE,
    );
    assert_eq!(dom.namespace_of(svg), Namespace::Svg);
    assert!(!dom.is_html_namespace(svg));
    assert!(dom.world().get::<&Namespace>(svg).is_ok());
}

#[test]
fn create_element_ns_mathml() {
    let mut dom = EcsDom::new();
    let math = dom.create_element_ns(
        "math",
        Namespace::MathMl,
        Attributes::default(),
        NewNodeOwner::NONE,
    );
    assert_eq!(dom.namespace_of(math), Namespace::MathMl);
    assert!(!dom.is_html_namespace(math));
}

#[test]
fn create_element_ns_html_stays_sparse() {
    // Passing `Namespace::Html` to the namespaced constructor must NOT
    // attach a component (the absent-⇒-Html invariant is preserved).
    let mut dom = EcsDom::new();
    let div = dom.create_element_ns(
        "div",
        Namespace::Html,
        Attributes::default(),
        NewNodeOwner::NONE,
    );
    assert!(
        dom.world().get::<&Namespace>(div).is_err(),
        "Html namespace must stay component-free (sparse invariant)"
    );
    assert_eq!(dom.namespace_of(div), Namespace::Html);
    assert!(dom.is_html_namespace(div));
}

#[test]
fn namespace_of_defaults_html_for_non_element() {
    // A non-element entity has no namespace; `namespace_of` returns the
    // `Html` default, but `is_html_namespace` is false (not an element).
    let mut dom = EcsDom::new();
    let text = dom.create_text_ownerless_fixture("hi");
    assert_eq!(dom.namespace_of(text), Namespace::Html);
    assert!(!dom.is_html_namespace(text));
}

#[test]
fn namespace_uri_constants() {
    assert_eq!(Namespace::Html.uri(), "http://www.w3.org/1999/xhtml");
    assert_eq!(Namespace::Svg.uri(), "http://www.w3.org/2000/svg");
    assert_eq!(
        Namespace::MathMl.uri(),
        "http://www.w3.org/1998/Math/MathML"
    );
}

// --- resolve_attribute_qname (DOM §4.9 get/set/has/remove step 1) ----------

#[test]
fn resolve_attribute_qname_html_lowercases() {
    // HTML-namespace element: a mixed-case name is ASCII-lowercased so the
    // whole attribute IDL surface keys on the canonical form.
    let mut dom = EcsDom::new();
    let div = elem(&mut dom, "div");
    assert_eq!(
        dom.resolve_attribute_qname(div, &"ID".into()).as_ref(),
        "id"
    );
    assert_eq!(
        dom.resolve_attribute_qname(div, &"DaTa-Foo".into())
            .as_ref(),
        "data-foo"
    );
    // An already-lowercase name resolves to itself.
    assert_eq!(
        dom.resolve_attribute_qname(div, &"class".into()).as_ref(),
        "class"
    );
}

#[test]
fn resolve_attribute_qname_html_returns_owned() {
    // The HTML arm allocates an owned lowercase copy (it cannot borrow the
    // argument because the casing differs).
    let mut dom = EcsDom::new();
    let div = elem(&mut dom, "div");
    assert!(matches!(
        dom.resolve_attribute_qname(div, &"ViewBox".into()),
        Cow::Owned(_)
    ));
}

#[test]
fn resolve_attribute_qname_svg_case_preserves() {
    // SVG-namespace element: the local name is preserved verbatim (`viewBox`
    // must NOT collapse to `viewbox`).
    let mut dom = EcsDom::new();
    let svg = dom.create_element_ns(
        "svg",
        Namespace::Svg,
        Attributes::default(),
        NewNodeOwner::NONE,
    );
    assert_eq!(
        dom.resolve_attribute_qname(svg, &"viewBox".into()).as_ref(),
        "viewBox"
    );
    // Borrowed, not owned — case-preserving arm returns the argument as-is.
    assert!(matches!(
        dom.resolve_attribute_qname(svg, &"viewBox".into()),
        Cow::Borrowed(_)
    ));
}

#[test]
fn resolve_attribute_qname_mathml_case_preserves() {
    let mut dom = EcsDom::new();
    let math = dom.create_element_ns(
        "math",
        Namespace::MathMl,
        Attributes::default(),
        NewNodeOwner::NONE,
    );
    assert_eq!(
        dom.resolve_attribute_qname(math, &"definitionURL".into())
            .as_ref(),
        "definitionURL"
    );
}

#[test]
fn resolve_attribute_qname_non_element_borrows() {
    // `is_html_namespace` is false for non-elements, so the resolver takes the
    // case-preserving (Borrowed) arm — defensive, never lowercases.
    let mut dom = EcsDom::new();
    let text = dom.create_text_ownerless_fixture("hi");
    assert_eq!(
        dom.resolve_attribute_qname(text, &"FOO".into()).as_ref(),
        "FOO"
    );
    assert!(matches!(
        dom.resolve_attribute_qname(text, &"FOO".into()),
        Cow::Borrowed(_)
    ));
}

#[test]
fn is_base_element_html_namespace_only() {
    // HTML `<base>` is the document base; a foreign-namespace `<base>`
    // look-alike (HTML §4.2.3 restricts `<base>` to the HTML namespace) is
    // not.
    let mut dom = EcsDom::new();
    let html_base = elem(&mut dom, "base");
    assert!(dom.is_base_element(html_base));

    let svg_base = dom.create_element_ns(
        "base",
        Namespace::Svg,
        Attributes::default(),
        NewNodeOwner::NONE,
    );
    assert!(
        !dom.is_base_element(svg_base),
        "foreign-namespace <base> is not the document base element"
    );
}

#[test]
fn element_name_queries_separate_html_expanded_and_local_matches() {
    use crate::ElementNameQuery::{Expanded, Html, Local, MathMl, Svg};
    use elidex_plugin::DomString;

    let local = DomString::from("a");
    let custom = DomString::from("urn:x");
    let html = DomString::from(Namespace::Html.uri());

    let mut dom = EcsDom::new();
    for ns in [Namespace::Html, Namespace::Svg, Namespace::MathMl] {
        let link = dom.create_element_ns("a", ns, Attributes::default(), NewNodeOwner::NONE);
        assert_eq!(
            dom.matches_element_name(link, Html("a")),
            ns == Namespace::Html
        );
        let uri = DomString::from(ns.uri());
        assert!(dom.matches_element_name(link, Expanded(Some(&uri), &local)));
        assert_eq!(
            dom.matches_element_name(link, Expanded(Some(&html), &local)),
            ns == Namespace::Html
        );
        assert!(!dom.matches_element_name(link, Expanded(Some(&custom), &local)));
        assert!(!dom.matches_element_name(link, Expanded(None, &local)));
        assert_eq!(
            dom.matches_element_name(link, Svg("a")),
            ns == Namespace::Svg
        );
        assert_eq!(
            dom.matches_element_name(link, MathMl("a")),
            ns == Namespace::MathMl
        );
        assert!(dom.matches_element_name(link, Local("a")));
        assert!(!dom.matches_element_name(link, Local("A")));
        assert!(!dom.matches_element_name(link, Expanded(Some(&uri), &DomString::from("A"))));
    }
    let replacement = elem(&mut dom, "\u{fffd}");
    let isolated = DomString::from_units(vec![0xd800]);
    assert!(!dom.matches_element_name(replacement, Expanded(Some(&html), &isolated)));

    let upper = elem(&mut dom, "BASE");
    assert!(dom.matches_element_name(upper, Html("BASE")));
    assert!(!dom.matches_element_name(upper, Html("base")));

    let text = dom.create_text_ownerless_fixture("a");
    for query in [Html("a"), Expanded(Some(&html), &local), Local("a")] {
        assert!(!dom.matches_element_name(text, query));
    }
}

#[test]
fn base_and_template_require_exact_html_names() {
    let mut dom = EcsDom::new();
    for (ns, base, template, expected) in [
        (Namespace::Html, "base", "template", true),
        (Namespace::Html, "BASE", "TEMPLATE", false),
        (Namespace::Svg, "base", "template", false),
        (Namespace::MathMl, "base", "template", false),
    ] {
        let mut create =
            |tag: &str| dom.create_element_ns(tag, ns, Attributes::default(), NewNodeOwner::NONE);
        let base = create(base);
        let template = create(template);
        assert_eq!(dom.namespace_of(base).uri(), ns.uri());
        assert_eq!(dom.namespace_of(template).uri(), ns.uri());
        assert_eq!(dom.is_base_element(base), expected);
        assert_eq!(dom.is_template_element(template), expected);
    }
}

#[test]
fn element_equality_includes_namespace_and_exact_local_name() {
    let mut dom = EcsDom::new();
    let [html, other, upper, svg] = [
        (Namespace::Html, "slot"),
        (Namespace::Html, "slot"),
        (Namespace::Html, "SLOT"),
        (Namespace::Svg, "slot"),
    ]
    .map(|(ns, name)| {
        dom.create_element_ns(
            name,
            ns,
            Attributes::default(),
            crate::NewNodeOwner::ownerless_fixture(),
        )
    });
    assert!(dom.nodes_equal(html, other));
    assert!(dom.is_slot_element(html));
    for node in [upper, svg] {
        assert!(!dom.same_expanded_name(html, node));
        assert!(!dom.nodes_equal(html, node));
        assert!(!dom.is_slot_element(node));
    }
}

#[test]
fn an_html_name_is_found_among_the_names_given() {
    let mut dom = EcsDom::new();
    let names = ["input", "button"];
    let mut found = |local: &str, namespace| {
        let node =
            dom.create_element_ns(local, namespace, Attributes::default(), NewNodeOwner::NONE);
        dom.html_name_among(node, &names)
    };
    assert_eq!(found("button", Namespace::Html), Some("button"));
    assert_eq!(found("input", Namespace::Html), Some("input"));
    for (local, namespace) in [
        ("select", Namespace::Html),
        ("BUTTON", Namespace::Html),
        ("button", Namespace::Svg),
        ("input", Namespace::MathMl),
    ] {
        assert_eq!(found(local, namespace), None, "{local}");
    }
    let text = dom.create_text_ownerless_fixture("input");
    assert_eq!(dom.html_name_among(text, &names), None);
}

#[test]
fn only_elements_receive_tags_at_creation_and_clone() {
    let mut dom = EcsDom::new();
    let element = elem(&mut dom, "a");
    let text = dom.create_text_ownerless_fixture("a");
    let nodes = [
        element,
        text,
        dom.create_comment_ownerless_fixture("a"),
        dom.create_document_fragment_ownerless_fixture(),
        dom.create_document_node(),
        dom.create_document_type("html", "", "", NewNodeOwner::NONE),
    ];
    for node in nodes {
        let owner = dom.node_document_for_new_nodes(node);
        let copy = dom.clone_node_shallow(node, owner).unwrap();
        for id in [node, copy] {
            assert_eq!(
                dom.world().get::<&crate::TagType>(id).is_ok(),
                node == element
            );
        }
    }
    // A malformed source must not spread an element payload to a text clone.
    dom.world_mut()
        .insert_one(text, crate::TagType("a".into()))
        .unwrap();
    let owner = dom.node_document_for_new_nodes(text);
    let copy = dom.clone_node_shallow(text, owner).unwrap();
    assert_eq!(dom.node_kind(copy), Some(NodeKind::Text));
    assert!(dom.world().get::<&crate::TagType>(copy).is_err());
}
