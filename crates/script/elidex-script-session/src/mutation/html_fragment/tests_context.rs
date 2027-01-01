//! Fragment context and replacement through the shared innerHTML setter.
use super::{apply_set_inner_html, SetInnerHtmlOptions};
use elidex_ecs::{Attributes, EcsDom, Entity, Namespace, TextContent};
use elidex_plugin::DomString;

fn replace(dom: &mut EcsDom, target: Entity, markup: &DomString) -> Vec<Entity> {
    let old = dom.children(target);
    let scripting = match dom.document_root() {
        Some(document) => crate::ScriptingContext::Bound {
            document,
            flags: elidex_plugin::SandboxingFlagSet::unsandboxed(),
        },
        None => crate::ScriptingContext::Inert,
    };
    let record =
        apply_set_inner_html(dom, target, markup, SetInnerHtmlOptions::new(scripting)).unwrap();
    let children = dom.children(target);
    assert_eq!(record.target, target);
    assert_eq!(record.removed_nodes, old);
    assert_eq!(record.added_nodes, children);
    for child in old {
        assert_eq!(dom.get_parent(child), None);
    }
    children
}

fn check_text(dom: &EcsDom, node: Entity, unit: u16) {
    let text = dom.world().get::<&TextContent>(node).unwrap();
    assert!(text.0.units().eq([unit]));
}

#[test]
fn inner_html_rechecks_annotation_encoding_on_every_replacement() {
    for encoding in ["text/html", "ApPlIcAtIoN/XhTmL+XmL"] {
        for initial in [true, false] {
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            let target = dom.create_element_ns(
                "annotation-xml",
                Namespace::MathMl,
                Attributes::default(),
                dom.node_document_for_new_nodes(doc),
            );
            assert!(dom.append_child(doc, target));
            for enabled in [initial, !initial] {
                if enabled {
                    let _ = dom.set_attribute(target, "encoding", encoding);
                } else {
                    let _ = dom.remove_attribute(target, "encoding");
                }
                let expected = if enabled {
                    Namespace::Html
                } else {
                    Namespace::MathMl
                };
                for unit in [0x61, 0xd800] {
                    let input = DomString::from_units(
                        "<x>"
                            .encode_utf16()
                            .chain([unit])
                            .chain("</x>".encode_utf16())
                            .collect(),
                    );
                    let children = replace(&mut dom, target, &input);
                    assert_eq!(children.len(), 1);
                    let x = children[0];
                    assert!(dom.matches_element_name(x, elidex_ecs::ElementNameQuery::Local("x")));
                    assert_eq!(dom.namespace_of(x), expected);
                    let contents = dom.children(x);
                    assert_eq!(contents.len(), 1);
                    check_text(&dom, contents[0], unit);
                }
            }
        }
    }
}

#[test]
fn inner_html_observes_form_ancestor_during_recovery() {
    let input = DomString::from_units(
        std::iter::once(0xd800)
            .chain("<form><b></b></form>".encode_utf16())
            .collect(),
    );
    for inside in [true, false] {
        let mut dom = EcsDom::new();
        let parent = dom.create_element_ownerless_fixture(
            if inside { "form" } else { "section" },
            Attributes::default(),
        );
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let old = dom.create_element_ownerless_fixture("span", Attributes::default());
        assert!(dom.append_child(parent, div));
        assert!(dom.append_child(div, old));
        let children = replace(&mut dom, div, &input);
        assert_eq!(dom.children(parent), [div]);
        assert_eq!(children.len(), 2);
        check_text(&dom, children[0], 0xd800);
        if inside {
            assert!(dom.matches_element_name(children[1], elidex_ecs::ElementNameQuery::Html("b")));
        } else {
            assert!(
                dom.matches_element_name(children[1], elidex_ecs::ElementNameQuery::Html("form"))
            );
            let nested = dom.children(children[1]);
            assert_eq!(nested.len(), 1);
            assert!(dom.matches_element_name(nested[0], elidex_ecs::ElementNameQuery::Html("b")));
        }
    }
}

#[test]
fn recovered_attribute_context_and_source_share_transport() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let target = dom.create_element_ns(
        "annotation-xml",
        Namespace::MathMl,
        Attributes::default(),
        dom.node_document_for_new_nodes(doc),
    );
    assert!(dom.append_child(doc, target));
    let key = DomString::from_units(vec![97, 0xd800]);
    for (unpaired_context, unpaired_source) in [(false, false), (true, false), (false, true)] {
        if unpaired_context {
            dom.set_attribute(target, &key, "scalar");
        } else {
            dom.remove_attribute(target, &key);
        }
        let units: Vec<_> = "\u{80}\u{e000}"
            .encode_utf16()
            .chain(unpaired_source.then_some(0xdc00))
            .collect();
        let input = DomString::from_units(
            "</bogus><x title='"
                .encode_utf16()
                .chain(units.iter().copied())
                .chain("'></x>".encode_utf16())
                .collect(),
        );
        for (encoding, namespace) in [
            (Some("text/html".into()), Namespace::Html),
            (
                Some(DomString::from_units(
                    "text/html".encode_utf16().chain([0xd800]).collect(),
                )),
                Namespace::MathMl,
            ),
            (Some("ApPlIcAtIoN/XhTmL+XmL".into()), Namespace::Html),
            (None, Namespace::MathMl),
        ] {
            if let Some(value) = encoding {
                dom.set_attribute(target, "encoding", value);
            } else {
                dom.remove_attribute(target, "encoding");
            }
            let children = replace(&mut dom, target, &input);
            assert_eq!(children.len(), 1);
            assert_eq!(dom.namespace_of(children[0]), namespace);
            assert_eq!(
                dom.get_attribute(children[0], "title"),
                Some(DomString::from_units(units.clone()))
            );
        }
    }
}

#[test]
fn recovered_attribute_adjacent_html_emits_only_insertion() {
    let mut dom = EcsDom::new();
    let entity = dom.create_element_ownerless_fixture("div", Attributes::default());
    let html = DomString::from_units(
        "<i a"
            .encode_utf16()
            .chain([0xd800, 61, 0xdc00])
            .chain("></i>".encode_utf16())
            .collect(),
    );
    let record = crate::apply_insert_adjacent_html(
        &mut dom,
        entity,
        "beforeend",
        &html,
        crate::ScriptingContext::Inert,
    )
    .unwrap()
    .unwrap();
    let children = dom.children(entity);
    assert_eq!(record.target, entity);
    assert_eq!(record.added_nodes, children);
    assert_eq!(
        dom.get_attribute(children[0], &DomString::from_units(vec![97, 0xd800])),
        Some(DomString::from_units(vec![0xdc00]))
    );
}
