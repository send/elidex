//! Handler-direct tests for the HTML §8.5 parsing and serialization surface
//! (`GetInnerHtml` and the `serialize_*` functions in `markup.rs`). Split out
//! of `tests_tree.rs` together with the code they test (`element/markup.rs`).

use super::*;
use elidex_ecs::{Attributes, EcsDom, ShadowRootMode};
use elidex_plugin::JsValue;
use elidex_script_session::{DomApiHandler, SessionCore};

use crate::test_util::setup;

#[test]
fn inner_html_serialization() {
    let (mut dom, parent, _, mut session) = setup();
    let text = dom.create_text_ownerless_fixture("hello <world>");
    dom.append_child(parent, text);

    let handler = GetInnerHtml;
    let result = handler.invoke(parent, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String("hello &lt;world&gt;".into()));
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

    let mut session = SessionCore::new();
    let handler = GetInnerHtml;
    let result = handler.invoke(div, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String("<br><img src=\"test.png\">".into()));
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

    let mut session = SessionCore::new();
    let result = GetInnerHtml
        .invoke(div, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(
        result,
        JsValue::String("<p>A</p>\n  <p>B</p>".into()),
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

    let mut session = SessionCore::new();
    let handler = GetInnerHtml;
    let result = handler.invoke(div, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String("<p class=\"intro\">hi</p>".into()));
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

    let html = serialize_inner_html(host, &dom);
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
    let html = serialize_outer_html(button, &dom);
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
    let html = serialize_outer_html(button, &dom);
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
    let html = serialize_outer_html(el, &dom);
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
    let html = serialize_outer_html(button, &dom);
    let html = html.to_scalar();
    assert!(
        html.contains("is=\"x&quot; onclick=&quot;evil\""),
        "synthetic is value must route through escape_attr: {html}"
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
    let html = serialize_outer_html(el, &dom);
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
    let html = serialize_outer_html(el, &dom);
    let html = html.to_scalar();
    assert_eq!(html, r#"<button is="button"></button>"#);
}

#[test]
fn markup_ingress_preserves_isolated_unit() {
    let (mut dom, parent, _, mut session) = setup();
    let input = elidex_plugin::DomString::from_units(vec![0xd800, 0xd83d, 0xde00]);
    SetInnerHtml
        .invoke(parent, &[JsValue::String(input)], &mut session, &mut dom)
        .unwrap();
    session.flush(&mut dom);
    let text = collect_text_content(parent, &dom);
    assert_eq!(text.units().collect::<Vec<_>>(), [0xd800, 0xd83d, 0xde00]);
}

#[test]
fn adjacent_markup_replays_once_at_requested_position() {
    for (unit, reference) in [(0xd800, "&#xD800;"), (0xdc00, "&#xDC00;")] {
        let (mut dom, parent, old, mut session) = setup();
        assert!(dom.append_child(parent, old));
        let input = format!("<b>ok</b>@�{reference}<!--@{reference}-->")
            .encode_utf16()
            .map(|u| if u == 64 { unit } else { u })
            .collect();
        InsertAdjacentHtml
            .invoke(
                parent,
                &[
                    JsValue::String("afterbegin".into()),
                    JsValue::String(elidex_plugin::DomString::from_units(input)),
                ],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert_eq!(dom.children(parent), [old]);
        let records = session.flush(&mut dom);
        assert_eq!(records.len(), 1);
        let children = dom.children(parent);
        assert_eq!(children.len(), 4);
        assert_eq!(records[0].added_nodes, children[..3]);
        assert!(dom.has_tag(children[0], "b"));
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
        assert!(session.flush(&mut dom).is_empty());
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
            serialize_outer_html(el, &dom).units().collect::<Vec<_>>(),
            expected
        );
    }
}

fn script_with_literal_text() -> (EcsDom, elidex_ecs::Entity) {
    let mut dom = EcsDom::new();
    let script = dom.create_element_ownerless_fixture("script", Attributes::default());
    let child = dom.create_text_ownerless_fixture("<&>");
    assert!(dom.append_child(script, child));
    (dom, script)
}

#[test]
fn xc1_script_text_literal_entry() {
    let (dom, script) = script_with_literal_text();
    assert_eq!(serialize_inner_html(script, &dom), "<&>");
}

#[test]
fn xc1_script_text_literal_recursion() {
    let (dom, script) = script_with_literal_text();
    assert_eq!(serialize_outer_html(script, &dom), "<script><&></script>");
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
        serialize_node_to_string(button, &dom),
        "<button is=\"x-&#9;>\u{a0}\"></button>"
    );
}
