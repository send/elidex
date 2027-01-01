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
    )
    .unwrap());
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
    )
    .unwrap());
}

#[test]
fn moved_style_matches_only_the_new_document() {
    let (mut dom, mut session, doc, owner, id) = matching_sheet();
    let other = dom.create_document_node();
    assert!(dom.append_child(other, owner));
    let env = MediaEnvironment::default();
    assert!(!media_rule_matches(doc, owner, id, &env, &mut session, &mut dom).unwrap());
    assert!(media_rule_matches(other, owner, id, &env, &mut session, &mut dom).unwrap());
}

#[test]
fn deleted_media_rule_does_not_match() {
    let (mut dom, mut session, doc, owner, id) = matching_sheet();
    DeleteRule
        .invoke(owner, &[JsValue::Number(0.)], &mut session, &mut dom)
        .unwrap();
    let env = MediaEnvironment::default();
    assert!(super::rule_sheet(owner, Some(id), &mut session, &mut dom)
        .unwrap()
        .condition_matches(id, Some(&env)));
    assert!(!media_rule_matches(doc, owner, id, &env, &mut session, &mut dom).unwrap());
}

#[test]
fn direct_sheet_operations_check_before_parsing_or_editing() {
    use super::{DomApiErrorKind, LinkStylesheet, MediaEdit, RuleCssText, RuleStyleLength};
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut session = SessionCore::new();
    let source: std::sync::Arc<str> = "@media screen { p {} }".into();
    for clean in [true, false] {
        let owner = dom.create_element_with_owner(
            "link",
            elidex_ecs::Attributes::default(),
            dom.node_document_for_new_nodes(doc),
        );
        assert!(dom.append_child(doc, owner));
        dom.world_mut()
            .insert_one(
                owner,
                LinkStylesheet {
                    source: source.clone(),
                    version: 1,
                    href: "https://example.test/s.css".into(),
                    origin_clean: clean,
                },
            )
            .unwrap();
        if clean {
            assert!(super::rule_sheet(owner, None, &mut session, &mut dom)
                .unwrap()
                .single_rule_id()
                .is_some());
            continue;
        }
        let next = session.cssom_next_rule_id;
        let id = JsValue::Number(1.);
        for (op, args) in [
            (
                &InsertRule as &dyn DomApiHandler,
                vec![JsValue::String("{".into())],
            ),
            (&DeleteRule, vec![JsValue::Number(100.)]),
            (
                &MediaEdit::Set,
                vec![id.clone(), JsValue::String("print".into())],
            ),
            (&RuleCssText, vec![id.clone()]),
            (&RuleStyleLength, vec![id]),
        ] {
            let err = op.invoke(owner, &args, &mut session, &mut dom).unwrap_err();
            assert_eq!(err.kind, DomApiErrorKind::SecurityError);
        }
        assert_eq!(
            media_rule_matches(
                doc,
                owner,
                1,
                &MediaEnvironment::default(),
                &mut session,
                &mut dom
            )
            .unwrap_err()
            .kind,
            DomApiErrorKind::SecurityError
        );
        assert!(!session.cssom_sheets.contains_key(&owner));
        assert_eq!(session.cssom_next_rule_id, next);
        let sheet = dom.world().get::<&LinkStylesheet>(owner).unwrap();
        assert_eq!(sheet.version, 1);
        assert!(std::sync::Arc::ptr_eq(&sheet.source, &source));
    }
}
