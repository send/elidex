//! HTML §8.5 parsing and serialization.

use super::*;
use elidex_ecs::{Attributes, EcsDom, Namespace, NewNodeOwner, ShadowRootMode};
use elidex_plugin::JsValue;
use elidex_script_session::{
    apply_insert_adjacent_html, apply_set_inner_html, DomApiHandler, ScriptingContext,
    SetInnerHtmlOptions,
};

use crate::test_util::setup;

#[test]
fn inner_html_serialization() {
    let (mut dom, parent, _, _) = setup();
    let text = dom.create_text_ownerless_fixture("hello <world>");
    dom.append_child(parent, text);

    let result = serialize_inner_html(parent, &dom, ScriptingContext::Inert);
    assert_eq!(result, "hello &lt;world&gt;");
}

#[test]
fn inner_html_void_elements() {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let br = dom.create_element_ownerless_fixture("br", Attributes::default());
    let mut img_attrs = Attributes::default();
    img_attrs.set("src", "test.png");
    let img = dom.create_element_ownerless_fixture("img", img_attrs);
    dom.append_child(div, br);
    dom.append_child(div, img);

    let result = serialize_inner_html(div, &dom, ScriptingContext::Inert);
    assert_eq!(result, "<br><img src=\"test.png\">");
}

#[test]
fn inner_html_preserves_inter_element_whitespace() {
    // §11.3 whitespace unify: with the tolerant parser retaining inter-element
    // whitespace text nodes, serialization must round-trip them — a
    // whitespace-only text child is emitted verbatim, not dropped (outerHTML /
    // innerHTML fidelity for indented markup).
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let p1 = dom.create_element_ownerless_fixture("p", Attributes::default());
    let a = dom.create_text_ownerless_fixture("A");
    dom.append_child(p1, a);
    let ws = dom.create_text_ownerless_fixture("\n  ");
    let p2 = dom.create_element_ownerless_fixture("p", Attributes::default());
    let b = dom.create_text_ownerless_fixture("B");
    dom.append_child(p2, b);
    dom.append_child(div, p1);
    dom.append_child(div, ws);
    dom.append_child(div, p2);

    let result = serialize_inner_html(div, &dom, ScriptingContext::Inert);
    assert_eq!(
        result, "<p>A</p>\n  <p>B</p>",
        "inter-element whitespace must round-trip through innerHTML serialization"
    );
}

#[test]
fn inner_html_nested() {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let mut p_attrs = Attributes::default();
    p_attrs.set("class", "intro");
    let p = dom.create_element_ownerless_fixture("p", p_attrs);
    let text = dom.create_text_ownerless_fixture("hi");
    dom.append_child(div, p);
    dom.append_child(p, text);

    let result = serialize_inner_html(div, &dom, ScriptingContext::Inert);
    assert_eq!(result, "<p class=\"intro\">hi</p>");
}

#[test]
fn serialize_inner_html_excludes_shadow_root_subtree() {
    // WHATWG DOM §4.8 + HTML §2.7.3: `host.innerHTML` MUST NOT leak
    // shadow content (encapsulation).  Without the `ShadowRoot` skip
    // in `serialize_node`, the shadow root child entity (which carries
    // no TagType) would recurse into its own children + serialize them
    // as if they belonged to the host's light DOM — breaching
    // encapsulation for both open and closed shadows.  This regression
    // test locks the skip introduced in PR `#11-shadow-dom-surface` (D-15).
    let mut dom = EcsDom::new();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    // Light-DOM child + shadow root with its own content.
    let light = dom.create_element_ownerless_fixture("span", Attributes::default());
    assert!(dom.append_child(host, light));
    let shadow = dom
        .attach_shadow(host, ShadowRootMode::Open)
        .expect("attach_shadow on <div> succeeds");
    let shadow_child = dom.create_element_ownerless_fixture("b", Attributes::default());
    assert!(dom.append_child(shadow, shadow_child));

    let html = serialize_inner_html(host, &dom, ScriptingContext::Inert);
    let html = html.to_scalar();
    assert!(
        html.contains("<span>"),
        "light DOM child must serialize: {html}"
    );
    assert!(
        !html.contains("<b>"),
        "shadow root content must NOT serialize: {html}"
    );
}

// ---------------------------------------------------------------------------
// HTML §13.3 "Serializing HTML fragments" — is-value compensation step
// ---------------------------------------------------------------------------

#[test]
fn serialize_emits_is_for_customized_builtin_without_attr() {
    // createElement(tag, {is}) sets no `is` content attribute (DOM
    // §4.5); the serializer must append ` is="..."` from the
    // CustomElementState (the is-value slot) so the markup
    // round-trips. The round-trip itself: element_init re-derives the
    // same component from the emitted attribute.
    let mut dom = EcsDom::new();
    let button = dom.create_element_ownerless_fixture("button", Attributes::default());
    dom.world_mut()
        .insert_one(
            button,
            elidex_custom_elements::CustomElementState::for_created_element(
                "button",
                Some(&"my-btn".into()),
                elidex_ecs::Namespace::Html,
            )
            .unwrap(),
        )
        .unwrap();
    let html = serialize_outer_html(button, &dom, ScriptingContext::Inert);
    let html = html.to_scalar();
    assert_eq!(html, r#"<button is="my-btn"></button>"#);
}

#[test]
fn serialize_no_double_is_when_attr_present() {
    // Author markup `<button is="my-btn">` carries the attribute in
    // Attributes — the compensation step must not emit a second copy.
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("is", "my-btn");
    let button = dom.create_element_ownerless_fixture("button", attrs);
    dom.world_mut()
        .insert_one(
            button,
            elidex_custom_elements::CustomElementState::undefined("my-btn"),
        )
        .unwrap();
    let html = serialize_outer_html(button, &dom, ScriptingContext::Inert);
    let html = html.to_scalar();
    assert_eq!(html.matches("is=").count(), 1);
}

#[test]
fn serialize_no_is_for_autonomous_custom_element() {
    // Autonomous CE: definition_name == local name — nothing to
    // compensate (the tag itself carries the identity).
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("my-widget", Attributes::default());
    dom.world_mut()
        .insert_one(
            el,
            elidex_custom_elements::CustomElementState::undefined("my-widget"),
        )
        .unwrap();
    let html = serialize_outer_html(el, &dom, ScriptingContext::Inert);
    let html = html.to_scalar();
    assert_eq!(html, "<my-widget></my-widget>");
}

#[test]
fn serialize_escapes_synthetic_is_value() {
    // The is value is an arbitrary author string (step 6.3 imposes no
    // validity) — raw emission would inject markup.
    let mut dom = EcsDom::new();
    let button = dom.create_element_ownerless_fixture("button", Attributes::default());
    dom.world_mut()
        .insert_one(
            button,
            elidex_custom_elements::CustomElementState::for_created_element(
                "button",
                Some(&r#"x" onclick="evil"#.into()),
                elidex_ecs::Namespace::Html,
            )
            .unwrap(),
        )
        .unwrap();
    let html = serialize_outer_html(button, &dom, ScriptingContext::Inert);
    let html = html.to_scalar();
    assert!(
        html.contains("is=\"x&quot; onclick=&quot;evil\""),
        "synthetic is value must use attribute escaping: {html}"
    );
}

#[test]
fn serialize_emits_is_for_autonomous_element_with_is_value() {
    // Codex PR331 R1: `createElement('my-el', {is: 'my-other'})` — the
    // autonomous branch keys the definition on the tag but the
    // non-null is value lives in its own slot and must serialize
    // (DOM §4.9 sets the is value independently of step 6.3).
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("my-el", Attributes::default());
    dom.world_mut()
        .insert_one(
            el,
            elidex_custom_elements::CustomElementState::for_created_element(
                "my-el",
                Some(&"my-other".into()),
                elidex_ecs::Namespace::Html,
            )
            .unwrap(),
        )
        .unwrap();
    let html = serialize_outer_html(el, &dom, ScriptingContext::Inert);
    let html = html.to_scalar();
    assert_eq!(html, r#"<my-el is="my-other"></my-el>"#);
}

#[test]
fn serialize_emits_is_equal_to_local_name() {
    // Codex PR331 R2: an is value equal to the local name is still
    // non-null — HTML §13.3's condition is nullness, not inequality.
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("button", Attributes::default());
    dom.world_mut()
        .insert_one(
            el,
            elidex_custom_elements::CustomElementState::for_created_element(
                "button",
                Some(&"button".into()),
                elidex_ecs::Namespace::Html,
            )
            .unwrap(),
        )
        .unwrap();
    let html = serialize_outer_html(el, &dom, ScriptingContext::Inert);
    let html = html.to_scalar();
    assert_eq!(html, r#"<button is="button"></button>"#);
}

#[test]
fn markup_ingress_preserves_isolated_unit() {
    let (mut dom, parent, _, _) = setup();
    let input = elidex_plugin::DomString::from_units(vec![0xd800, 0xd83d, 0xde00]);
    apply_set_inner_html(
        &mut dom,
        parent,
        &input,
        SetInnerHtmlOptions::new(ScriptingContext::Inert),
    )
    .unwrap();
    let text = collect_text_content(parent, &dom);
    assert_eq!(text.units().collect::<Vec<_>>(), [0xd800, 0xd83d, 0xde00]);
}

fn styled_insertion(position: &str, with_child: bool, text: bool) -> String {
    use elidex_css::{parse_stylesheet, Origin};
    use elidex_plugin::Size;
    use elidex_script_session::ComponentKind;

    let (mut dom, host, old, mut session) = setup();
    let doc = dom.create_document_root();
    assert!(dom.append_child(doc, host));
    if with_child {
        assert!(dom.append_child(host, old));
    }
    let css = parse_stylesheet(
        "div::before {content:'L'} div::after {content:'R'}",
        Origin::Author,
    );
    let resolve = |dom: &mut EcsDom| {
        elidex_style::resolve_styles(dom, &[&css], Size::new(800.0, 600.0));
    };
    let order = |dom: &EcsDom| -> String {
        dom.children(host)
            .into_iter()
            .map(|node| {
                if node == old {
                    return 'o';
                }
                let data = dom.world().get::<&elidex_ecs::TextContent>(node).unwrap();
                let unit = data.0.units().next().unwrap();
                char::from_u32(u32::from(unit)).unwrap()
            })
            .collect()
    };
    resolve(&mut dom);
    assert_eq!(order(&dom), if with_child { "LoR" } else { "LR" });
    if position == "appendChild" {
        let node = dom.create_text_ownerless_fixture("x");
        let wrapper = session.get_or_create_wrapper(node, ComponentKind::TextNode);
        AppendChild
            .invoke(
                host,
                &[JsValue::ObjectRef(wrapper.to_raw())],
                &mut session,
                &mut dom,
            )
            .unwrap();
    } else {
        let target = if matches!(position, "beforebegin" | "afterend") {
            old
        } else {
            host
        };
        if text {
            InsertAdjacentText
                .invoke(
                    target,
                    &[
                        JsValue::String(position.into()),
                        JsValue::String("x".into()),
                    ],
                    &mut session,
                    &mut dom,
                )
                .unwrap();
        } else {
            apply_insert_adjacent_html(
                &mut dom,
                target,
                position,
                &"x".into(),
                ScriptingContext::Bound {
                    document: doc,
                    flags: elidex_plugin::SandboxingFlagSet::unsandboxed(),
                },
            )
            .unwrap()
            .unwrap();
        }
    }
    let immediate = order(&dom);
    resolve(&mut dom);
    let expected = match (with_child, position) {
        (false, _) => "LxR",
        (true, "afterbegin" | "beforebegin") => "LxoR",
        _ => "LoxR",
    };
    assert_eq!(order(&dom), expected, "{position}");
    immediate
}

#[test]
fn adjacent_positions_after_style_resolution() {
    for text in [false, true] {
        assert_eq!(styled_insertion("afterbegin", true, text), "LxoR");
    }
    assert_eq!(styled_insertion("beforebegin", true, false), "LxoR");
    let appended = styled_insertion("appendChild", true, false);
    for position in ["beforeend", "afterend"] {
        assert_eq!(styled_insertion(position, true, false), appended);
    }
    let empty = styled_insertion("appendChild", false, false);
    for position in ["afterbegin", "beforeend"] {
        assert_eq!(styled_insertion(position, false, false), empty);
    }
}

#[test]
fn adjacent_markup_inserts_synchronously_at_requested_position() {
    for (unit, reference) in [(0xd800, "&#xD800;"), (0xdc00, "&#xDC00;")] {
        let (mut dom, parent, old, _) = setup();
        assert!(dom.append_child(parent, old));
        let input = format!("<b>ok</b>@�{reference}<!--@{reference}-->")
            .encode_utf16()
            .map(|u| if u == 64 { unit } else { u })
            .collect();
        let record = apply_insert_adjacent_html(
            &mut dom,
            parent,
            "afterbegin",
            &elidex_plugin::DomString::from_units(input),
            ScriptingContext::Inert,
        )
        .unwrap()
        .unwrap();
        let children = dom.children(parent);
        assert_eq!(children.len(), 4);
        assert_eq!(record.added_nodes, children[..3]);
        assert!(dom.matches_element_name(children[0], elidex_ecs::ElementNameQuery::Html("b")));
        assert_eq!(children[3], old);
        assert_eq!(
            dom.world()
                .get::<&elidex_ecs::TextContent>(children[1])
                .unwrap()
                .0
                .units()
                .collect::<Vec<_>>(),
            [unit, 0xfffd, 0xfffd]
        );
        assert_eq!(
            dom.world()
                .get::<&elidex_ecs::CommentData>(children[2])
                .unwrap()
                .0
                .units()
                .collect::<Vec<_>>(),
            std::iter::once(unit)
                .chain(reference.encode_utf16())
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn attribute_key_serialization_uses_code_point_order() {
    use elidex_plugin::DomString;
    let high = DomString::from_units(vec![0x61, 0xd800]);
    let mut expected: Vec<u16> = "<div a".encode_utf16().collect();
    expected.push(0xd800);
    expected
        .extend("=\"h\" a\u{e000}=\"b\" a\u{fffd}=\"r\" a\u{10000}=\"p\"></div>".encode_utf16());
    for reverse in [false, true] {
        let mut dom = EcsDom::new();
        let el = dom.create_element_ownerless_fixture("div", Attributes::default());
        let mut cases = [
            (high.clone(), "h"),
            ("a\u{fffd}".into(), "r"),
            ("a\u{10000}".into(), "p"),
            ("a\u{e000}".into(), "b"),
        ];
        if reverse {
            cases.reverse();
        }
        for (name, value) in cases {
            dom.set_attribute(el, &name, value);
        }
        assert_eq!(
            serialize_outer_html(el, &dom, ScriptingContext::Inert)
                .units()
                .collect::<Vec<_>>(),
            expected
        );
    }
}

#[test]
fn xml_serialization_uses_attribute_rules_for_synthetic_is() {
    let mut dom = EcsDom::new();
    let button = dom.create_element_ownerless_fixture("button", Attributes::default());
    let state = elidex_custom_elements::CustomElementState::for_created_element(
        "button",
        Some(&"x-\t>\u{a0}".into()),
        elidex_ecs::Namespace::Html,
    )
    .unwrap();
    dom.world_mut().insert_one(button, state).unwrap();
    assert_eq!(
        serialize_node_to_string(button, &dom, ScriptingContext::Inert),
        "<button is=\"x-&#9;>\u{a0}\"></button>"
    );
}

fn text_parent(name: &str, ns: Namespace, data: &str) -> (EcsDom, elidex_ecs::Entity) {
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ns(
        name,
        ns,
        Attributes::default(),
        NewNodeOwner::ownerless_fixture(),
    );
    let child = dom.create_text_ownerless_fixture(data);
    assert!(dom.append_child(parent, child));
    (dom, parent)
}

#[test]
fn u1_html_text_replacements() {
    for (input, expected) in [
        ("&", "&amp;"),
        ("\u{a0}", "&nbsp;"),
        ("<", "&lt;"),
        (">", "&gt;"),
        ("\"", "\""),
    ] {
        let (dom, node) = text_parent("p", Namespace::Html, input);
        assert_eq!(
            serialize_inner_html(node, &dom, ScriptingContext::Inert),
            expected
        );
    }
}

#[test]
fn u2_html_attribute_replacements() {
    for (input, expected) in [
        ("&", "&amp;"),
        ("\u{a0}", "&nbsp;"),
        ("<", "&lt;"),
        (">", "&gt;"),
        ("\"", "&quot;"),
    ] {
        let mut dom = EcsDom::new();
        let node = dom.create_element_ownerless_fixture("button", Attributes::default());
        let state = elidex_custom_elements::CustomElementState::for_created_element(
            "button",
            Some(&format!("x-{input}").into()),
            Namespace::Html,
        )
        .unwrap();
        dom.world_mut().insert_one(node, state).unwrap();
        dom.set_attribute(node, "title", input);
        assert_eq!(
            serialize_outer_html(node, &dom, ScriptingContext::Inert),
            format!("<button is=\"x-{expected}\" title=\"{expected}\"></button>").as_str()
        );
    }
}

#[test]
fn u3_html_adjacent_replacements_preserve_units() {
    use elidex_plugin::DomString;
    let (dom, node) = text_parent("p", Namespace::Html, "a\u{a0}<&b");
    assert_eq!(
        serialize_inner_html(node, &dom, ScriptingContext::Inert),
        "a&nbsp;&lt;&amp;b"
    );
    let mut dom = EcsDom::new();
    let node = dom.create_element_ownerless_fixture("p", Attributes::default());
    let input = DomString::from_units(vec![0xd800, 34, 38, 160, 60, 62, 0xdc00]);
    dom.set_attribute(node, "a", input.clone());
    let text = dom.create_text_ownerless_fixture(input);
    assert!(dom.append_child(node, text));
    let expected: Vec<u16> = "<p a=\""
        .encode_utf16()
        .chain([0xd800])
        .chain("&quot;&amp;&nbsp;&lt;&gt;".encode_utf16())
        .chain([0xdc00])
        .chain("\">".encode_utf16())
        .chain([0xd800])
        .chain("\"&amp;&nbsp;&lt;&gt;".encode_utf16())
        .chain([0xdc00])
        .chain("</p>".encode_utf16())
        .collect();
    assert_eq!(
        serialize_outer_html(node, &dom, ScriptingContext::Inert)
            .units()
            .collect::<Vec<_>>(),
        expected
    );
}

const RAW_PARENTS: [&str; 7] = [
    "script",
    "style",
    "xmp",
    "iframe",
    "noembed",
    "noframes",
    "plaintext",
];

#[test]
fn u4_literal_entry() {
    for name in RAW_PARENTS {
        let (dom, node) = text_parent(name, Namespace::Html, "<&>");
        assert_eq!(
            serialize_inner_html(node, &dom, ScriptingContext::Inert),
            "<&>",
            "{name}"
        );
    }
}

#[test]
fn u4_literal_recursion() {
    for name in RAW_PARENTS {
        let (dom, node) = text_parent(name, Namespace::Html, "<&>");
        assert_eq!(
            serialize_outer_html(node, &dom, ScriptingContext::Inert),
            format!("<{name}><&></{name}>").as_str()
        );
    }
}

#[test]
fn u5_svg_entry() {
    for name in ["style", "script"] {
        let (dom, node) = text_parent(name, Namespace::Svg, "<&>");
        assert_eq!(
            serialize_inner_html(node, &dom, ScriptingContext::Inert),
            "&lt;&amp;&gt;"
        );
    }
}

#[test]
fn u5_svg_recursion() {
    for name in ["style", "script"] {
        let (mut dom, node) = text_parent(name, Namespace::Svg, "<&>");
        let root = dom.create_element_ns(
            "svg",
            Namespace::Svg,
            Attributes::default(),
            NewNodeOwner::ownerless_fixture(),
        );
        assert!(dom.append_child(root, node));
        assert_eq!(
            serialize_outer_html(root, &dom, ScriptingContext::Inert),
            format!("<svg><{name}>&lt;&amp;&gt;</{name}></svg>").as_str()
        );
    }
}

fn noscript_document(
    create: fn(&mut EcsDom) -> elidex_ecs::Entity,
) -> (EcsDom, elidex_ecs::Entity, elidex_ecs::Entity) {
    let mut dom = EcsDom::new();
    let doc = create(&mut dom);
    let owner = dom.node_document_for_new_nodes(doc);
    let parent = dom.create_element_with_owner("div", Attributes::default(), owner);
    let ns = dom.create_element_with_owner("noscript", Attributes::default(), owner);
    let text = dom.create_text_with_owner("<p>&", owner);
    assert!(dom.append_child(doc, parent));
    assert!(dom.append_child(parent, ns));
    assert!(dom.append_child(ns, text));
    (dom, parent, ns)
}

#[test]
fn u6_noscript_literal_bound_like_entry() {
    let (dom, _, ns) = noscript_document(EcsDom::create_document_root);
    assert_eq!(
        serialize_inner_html(
            ns,
            &dom,
            ScriptingContext::Bound {
                document: dom.document_root().unwrap(),
                flags: elidex_plugin::SandboxingFlagSet::unsandboxed()
            }
        ),
        "<p>&"
    );
}

#[test]
fn u6_noscript_literal_bound_like_recursion() {
    let (dom, parent, _) = noscript_document(EcsDom::create_document_root);
    assert_eq!(
        serialize_outer_html(
            parent,
            &dom,
            ScriptingContext::Bound {
                document: dom.document_root().unwrap(),
                flags: elidex_plugin::SandboxingFlagSet::unsandboxed()
            }
        ),
        "<div><noscript><p>&</noscript></div>"
    );
}

#[test]
fn u6_noscript_escaped_plain_document_entry() {
    let (dom, _, ns) = noscript_document(EcsDom::create_document_node);
    assert_eq!(
        serialize_inner_html(ns, &dom, ScriptingContext::Inert),
        "&lt;p&gt;&amp;"
    );
}

#[test]
fn u6_noscript_escaped_plain_document_recursion() {
    let (dom, parent, _) = noscript_document(EcsDom::create_document_node);
    assert_eq!(
        serialize_outer_html(parent, &dom, ScriptingContext::Inert),
        "<div><noscript>&lt;p&gt;&amp;</noscript></div>"
    );
}

#[test]
fn html_void_entries_skip_children_only_in_html_namespace() {
    for name in [
        "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source",
        "track", "wbr", "basefont", "bgsound", "frame", "keygen", "param",
    ] {
        let (dom, node) = text_parent(name, Namespace::Html, "x");
        assert_eq!(
            serialize_inner_html(node, &dom, ScriptingContext::Inert),
            "",
            "{name}"
        );
        assert_eq!(
            serialize_outer_html(node, &dom, ScriptingContext::Inert),
            format!("<{name}>").as_str()
        );
        assert_eq!(dom.children_iter(node).count(), 1);
        let (dom, node) = text_parent(name, Namespace::Svg, "x");
        assert_eq!(
            serialize_inner_html(node, &dom, ScriptingContext::Inert),
            "x"
        );
        assert_eq!(
            serialize_outer_html(node, &dom, ScriptingContext::Inert),
            format!("<{name}>x</{name}>").as_str()
        );
    }
}

#[test]
fn html_shadow_template_order_and_selection() {
    let (mut dom, host) = text_parent("div", Namespace::Html, "light");
    let root = dom
        .attach_shadow_with_init(
            host,
            elidex_ecs::ShadowInit {
                mode: ShadowRootMode::Closed,
                delegates_focus: true,
                serializable: true,
                clonable: true,
                slot_assignment: elidex_ecs::SlotAssignmentMode::Manual,
                ..Default::default()
            },
        )
        .unwrap();
    let nested = dom.create_element_ownerless_fixture("span", Attributes::default());
    assert!(dom.append_child(root, nested));
    let inner = dom.attach_shadow(nested, ShadowRootMode::Open).unwrap();
    let child = dom.create_text_ownerless_fixture("nested");
    assert!(dom.append_child(inner, child));
    let start = r#"<template shadowrootmode="closed" shadowrootdelegatesfocus="" shadowrootserializable="" shadowrootslotassignment="manual" shadowrootclonable=""><span>"#;
    let end = "</span></template>light";
    assert_eq!(
        serialize_inner_html(host, &dom, ScriptingContext::Inert),
        "light"
    );
    let mut opts = SerializeOptions {
        serializable_shadow_roots: true,
        ..SerializeOptions::new(ScriptingContext::Inert)
    };
    assert_eq!(
        serialize_inner_html_with_options(host, &dom, &opts),
        format!("{start}{end}").as_str()
    );
    opts.serializable_shadow_roots = false;
    opts.explicit_shadow_roots.extend([inner, root]);
    assert_eq!(
        serialize_inner_html_with_options(host, &dom, &opts),
        format!("{start}<template shadowrootmode=\"open\">nested</template>{end}").as_str()
    );
}
