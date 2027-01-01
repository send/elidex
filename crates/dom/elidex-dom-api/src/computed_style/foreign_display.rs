//! CSS Display 3 §2.8 and Appendix B through getComputedStyle.
use super::*;
use elidex_ecs::{Attributes, Namespace, NewNodeOwner};
use elidex_plugin::Size;

fn append(dom: &mut EcsDom, parent: Entity, name: &str, ns: Namespace) -> Entity {
    let node = dom.create_element_ns(
        name,
        ns,
        Attributes::default(),
        NewNodeOwner::ownerless_fixture(),
    );
    assert!(dom.append_child(parent, node));
    node
}

fn resolve(dom: &mut EcsDom, css: &str) {
    let sheet = elidex_css::parse_stylesheet(css, elidex_css::Origin::Author);
    elidex_style::resolve_styles(dom, &[&sheet], Size::new(300., 200.));
}

fn display(dom: &mut EcsDom, node: Entity) -> JsValue {
    GetComputedStyle
        .invoke(
            node,
            &[JsValue::String("display".into())],
            &mut SessionCore::new(),
            dom,
        )
        .unwrap()
}

fn check(dom: &mut EcsDom, node: Entity, expected: &str) {
    assert_eq!(
        display(dom, node),
        JsValue::String(expected.into()),
        "{:?}",
        dom.classify_known_element(node, |_, name| name.to_owned())
    );
}

#[test]
fn foreign_contents_document_element() {
    for (name, ns) in [("svg", Namespace::Svg), ("math", Namespace::MathMl)] {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let root = append(&mut dom, doc, name, ns);
        resolve(&mut dom, "* { display: contents }");
        check(&mut dom, root, "block");
        resolve(&mut dom, "* { display: none }");
        check(&mut dom, root, "none");
    }
}

#[test]
fn foreign_contents_svg_parent_changes() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = append(&mut dom, doc, "html", Namespace::Html);
    let host = append(&mut dom, html, "div", Namespace::Html);
    let shadow = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let math = append(&mut dom, html, "math", Namespace::MathMl);
    let outer = append(&mut dom, html, "svg", Namespace::Svg);
    let foreign = append(&mut dom, outer, "foreignObject", Namespace::Svg);
    let inner = append(&mut dom, outer, "svg", Namespace::Svg);
    let child = append(&mut dom, inner, "g", Namespace::Svg);
    // Inline declarations still apply when document selectors cannot cross the shadow root.
    dom.set_attribute(inner, "style", "display: contents");
    dom.set_attribute(child, "style", "display: inherit");
    let mut actual = Vec::new();
    let mut expected = Vec::new();
    for (parent, value) in [
        (outer, "contents"),
        (html, "none"),
        (foreign, "none"),
        (shadow, "none"),
        (math, "none"),
        (outer, "contents"),
    ] {
        if dom.get_parent(inner) != Some(parent) {
            assert!(dom.append_child(parent, inner));
        }
        resolve(&mut dom, "svg { display: contents } g { display: inherit }");
        check(&mut dom, outer, "none");
        actual.push([display(&mut dom, inner), display(&mut dom, child)]);
        expected.push([JsValue::String(value.into()), JsValue::String(value.into())]);
    }
    assert_eq!(
        actual, expected,
        "SVG, HTML, foreignObject, ShadowRoot, MathML, SVG"
    );
}

#[test]
fn foreign_contents_element_categories() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let svg = append(&mut dom, doc, "svg", Namespace::Svg);
    let text = append(&mut dom, svg, "text", Namespace::Svg);
    let mut rows = vec![(text, "none")];
    for name in ["a", "g", "switch", "use"] {
        rows.push((append(&mut dom, svg, name, Namespace::Svg), "contents"));
    }
    for name in ["tspan", "textPath"] {
        rows.push((append(&mut dom, text, name, Namespace::Svg), "contents"));
    }
    for name in ["defs", "symbol", "path", "foreignObject"] {
        rows.push((append(&mut dom, svg, name, Namespace::Svg), "none"));
    }
    let math = append(&mut dom, svg, "math", Namespace::MathMl);
    rows.push((math, "none"));
    rows.push((append(&mut dom, math, "mi", Namespace::MathMl), "none"));
    resolve(&mut dom, "* { display: contents }");
    for (node, expected) in rows {
        check(&mut dom, node, expected);
    }
}
