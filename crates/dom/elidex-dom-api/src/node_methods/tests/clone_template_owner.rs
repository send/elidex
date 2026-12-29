//! C1 unit cell U14 (`docs/plans/2026-10-eh-attrs-c1-template-owner-document.md`
//! §6.2, D-C6): a deep clone of a template creates every node of the copy's
//! contents in the copy's contents' node document (HTML §4.12.3 template
//! *cloning steps* step 2; DOM §4.4 *clone a node* steps 2, 5, 6.7), so no
//! node is created in one document and adopted into another: the clone runs
//! no adopt walk and fires no `MutationEvent::Adopt`.
//!
//! A guard (green on the base and on C1's head). Its kill of the two clone
//! mutants of §6.3 (pass 3's contents children, pass 4's shadow children
//! cloned with the operation-wide document) is recorded in C1's PR.

use std::sync::{Arc, Mutex};

use super::*;
use crate::node_methods::clone::clone_node_with_shadow_honor;
use elidex_ecs::{MutationDispatcher, MutationEvent, ShadowInit};

/// Counts `MutationEvent::Adopt`.
struct AdoptCount(Arc<Mutex<usize>>);

impl MutationDispatcher for AdoptCount {
    fn dispatch(&mut self, event: &MutationEvent<'_>, _dom: &mut EcsDom) {
        if matches!(event, MutationEvent::Adopt { .. }) {
            *self.0.lock().unwrap() += 1;
        }
    }
}

fn el_in(dom: &mut EcsDom, tag: &str, document: Entity) -> Entity {
    let owner = dom.node_document_for_new_nodes(document);
    dom.create_element_with_owner(tag, Attributes::default(), owner)
}

fn template_in(dom: &mut EcsDom, document: Entity) -> (Entity, Entity) {
    let tpl = el_in(dom, "template", document);
    let owner = dom.node_document_for_new_nodes(tpl);
    let contents = dom.attach_template_contents(tpl, owner);
    (tpl, contents)
}

#[test]
fn u14_template_clone_runs_no_adopt() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    // tpl's contents: a nested template (with a child in its contents) and a
    // clonable shadow host (with a shadow child).
    let (tpl, contents) = template_in(&mut dom, doc);
    let (ntpl, nf) = template_in(&mut dom, doc);
    assert!(dom.append_child(contents, ntpl));
    let para = el_in(&mut dom, "p", doc);
    assert!(dom.append_child(nf, para));
    let host = el_in(&mut dom, "div", doc);
    assert!(dom.append_child(contents, host));
    let sr = dom
        .attach_shadow_with_init(
            host,
            ShadowInit {
                clonable: true,
                ..ShadowInit::default()
            },
        )
        .expect("div is a valid shadow host");
    let italic = el_in(&mut dom, "i", doc);
    assert!(dom.append_child(sr, italic));

    let adopts = Arc::new(Mutex::new(0));
    let _ = dom.set_mutation_dispatcher(Box::new(AdoptCount(Arc::clone(&adopts))));
    let walks = dom.adopt_walk_count();
    let copy = clone_node_with_shadow_honor(tpl, &mut dom, true).expect("tpl exists");

    // The copy's nested contents and shadow tree exist.
    let cf = dom.template_contents_fragment(copy).expect("copy contents");
    let copied = dom.children(cf);
    let cntpl = *copied.first().expect("nested template copied");
    let cnf = dom
        .template_contents_fragment(cntpl)
        .expect("nested contents");
    assert_eq!(dom.children(cnf).len(), 1, "nested contents child copied");
    let chost = *copied.last().expect("shadow host copied");
    let csr = dom.get_shadow_root(chost).expect("shadow root replicated");
    assert_eq!(dom.children(csr).len(), 1, "shadow child copied");

    assert_eq!(*adopts.lock().unwrap(), 0, "no Adopt during the clone");
    assert_eq!(
        dom.adopt_walk_count(),
        walks,
        "no adopt walk during the clone"
    );

    // Positive control: a node of another document appended into the copy's
    // contents is adopted (one walk, one event).
    let x = dom.create_document_node();
    let stranger = el_in(&mut dom, "b", x);
    assert!(dom.append_child(cf, stranger));
    assert_eq!(*adopts.lock().unwrap(), 1, "control: one Adopt");
    assert_eq!(dom.adopt_walk_count(), walks + 1, "control: one walk");
}

#[test]
fn import_node_constructs_in_the_destination_without_adoption() {
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let source = dom.create_document_root();
    let destination = dom.create_document_node();
    let (template, contents) = template_in(&mut dom, source);
    let child = el_in(&mut dom, "span", source);
    assert!(dom.append_child(contents, child));
    let old = dom.node_document(child);
    let walks = dom.adopt_walk_count();
    let registry = crate::registry::create_dom_registry();
    let handler = registry.resolve("importNode").unwrap();
    let args = [obj_ref_arg(template, &mut session), JsValue::Bool(true)];
    let JsValue::ObjectRef(raw) = handler
        .invoke(destination, &args, &mut session, &mut dom)
        .unwrap()
    else {
        panic!("expected tree")
    };
    let (copy, kind) = session
        .identity_map()
        .get(JsObjectRef::from_raw(raw))
        .unwrap();
    assert_eq!(kind, ComponentKind::Element);
    let fragment = dom.template_contents_fragment(copy).unwrap();
    assert_eq!(dom.node_document(copy), Some(destination));
    assert_ne!(dom.node_document(fragment), old);
    assert_eq!(
        dom.node_document(dom.children(fragment)[0]),
        dom.node_document(fragment)
    );
    assert_eq!(dom.node_document(child), old);
    assert_eq!(dom.get_parent(child), Some(contents));
    assert_eq!(dom.adopt_walk_count(), walks);
}

#[test]
fn import_node_rejects_unsupported_sources_before_registry_checks() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();
    let host = el_in(&mut dom, "div", doc);
    let shadow = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    for entity in [doc, shadow] {
        let kind = ComponentKind::from_node_kind(dom.node_kind(entity).unwrap());
        let raw = session.get_or_create_wrapper(entity, kind).to_raw();
        for registry in [JsValue::Undefined, JsValue::Bool(false)] {
            let args = [JsValue::ObjectRef(raw), JsValue::Bool(true), registry];
            let error = ImportNode
                .invoke(doc, &args, &mut session, &mut dom)
                .unwrap_err();
            assert_eq!(error.kind, DomApiErrorKind::NotSupportedError);
            assert!(error.message.contains("document or shadow root"));
        }
    }
    assert_eq!(
        check_import_registry(false, Some(true)).unwrap_err().kind,
        DomApiErrorKind::NotSupportedError
    );
}

#[test]
fn import_node_rejects_subobject_references() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();
    let host = el_in(&mut dom, "div", doc);
    let raw = session
        .get_or_create_wrapper(host, ComponentKind::Style)
        .to_raw();
    let error = ImportNode
        .invoke(doc, &[JsValue::ObjectRef(raw)], &mut session, &mut dom)
        .unwrap_err();
    assert_eq!(error.kind, DomApiErrorKind::TypeError);
}
