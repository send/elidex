//! CSS Conditional 3 §7.3 document association.
use super::{
    media_rule_matches, DeleteRule, DomApiHandler, EcsDom, Entity, InsertRule, JsValue, SessionCore,
};
use elidex_css::media::MediaEnvironment;

fn matching_sheet() -> (EcsDom, SessionCore, Entity, Entity, u64) {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let owner = dom.create_element_with_owner(
        "style",
        elidex_ecs::Attributes::default(),
        dom.node_document_for_new_nodes(doc),
    );
    assert!(dom.append_child(doc, owner));
    let mut session = SessionCore::new();
    InsertRule
        .invoke(
            owner,
            &[JsValue::String("@media screen { p {} }".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let id = session.cssom_sheets[&owner]
        .parsed
        .single_rule_id()
        .unwrap();
    assert!(media_rule_matches(
        doc,
        owner,
        id,
        &MediaEnvironment::default(),
        &mut session,
        &mut dom
    ));
    (dom, session, doc, owner, id)
}

#[test]
fn disconnected_style_does_not_match() {
    let (mut dom, mut session, doc, owner, id) = matching_sheet();
    assert!(dom.remove_child(doc, owner));
    assert!(!media_rule_matches(
        doc,
        owner,
        id,
        &MediaEnvironment::default(),
        &mut session,
        &mut dom
    ));
}

#[test]
fn moved_style_matches_only_the_new_document() {
    let (mut dom, mut session, doc, owner, id) = matching_sheet();
    let other = dom.create_document_node();
    assert!(dom.append_child(other, owner));
    let env = MediaEnvironment::default();
    assert!(!media_rule_matches(
        doc,
        owner,
        id,
        &env,
        &mut session,
        &mut dom
    ));
    assert!(media_rule_matches(
        other,
        owner,
        id,
        &env,
        &mut session,
        &mut dom
    ));
}

#[test]
fn deleted_media_rule_does_not_match() {
    let (mut dom, mut session, doc, owner, id) = matching_sheet();
    DeleteRule
        .invoke(owner, &[JsValue::Number(0.)], &mut session, &mut dom)
        .unwrap();
    let env = MediaEnvironment::default();
    assert!(super::rule_sheet(owner, Some(id), &mut session, &mut dom)
        .condition_matches(id, Some(&env)));
    assert!(!media_rule_matches(
        doc,
        owner,
        id,
        &env,
        &mut session,
        &mut dom
    ));
}
