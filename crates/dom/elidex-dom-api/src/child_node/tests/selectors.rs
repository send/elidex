use super::setup;
use crate::child_node::{Closest, Matches};
use elidex_ecs::{Attributes, EcsDom};
use elidex_plugin::JsValue;
use elidex_script_session::{DomApiErrorKind, DomApiHandler, JsObjectRef, SessionCore};

// ---- matches ----

#[test]
fn matches_tag() {
    let (mut dom, _body, div, _span, _p, mut session) = setup();

    let handler = Matches;
    let result = handler
        .invoke(
            div,
            &[JsValue::String("div".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::Bool(true));
}

#[test]
fn matches_class() {
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("class", "active");
    let el = dom.create_element_ownerless_fixture("div", attrs);
    let mut session = SessionCore::new();

    let handler = Matches;
    let result = handler
        .invoke(
            el,
            &[JsValue::String(".active".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::Bool(true));
}

#[test]
fn matches_no_match() {
    let (mut dom, _body, div, _span, _p, mut session) = setup();

    let handler = Matches;
    let result = handler
        .invoke(
            div,
            &[JsValue::String("span".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::Bool(false));
}

#[test]
fn matches_invalid_selector() {
    let (mut dom, _body, div, _span, _p, mut session) = setup();

    let handler = Matches;
    let result = handler.invoke(
        div,
        &[JsValue::String(">>>".into())],
        &mut session,
        &mut dom,
    );
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().kind, DomApiErrorKind::SyntaxError);
}

// ---- closest ----

#[test]
fn closest_self() {
    let (mut dom, _body, div, _span, _p, mut session) = setup();

    let handler = Closest;
    let result = handler
        .invoke(
            div,
            &[JsValue::String("div".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    // Should return an ObjectRef for `div` itself.
    assert!(matches!(result, JsValue::ObjectRef(_)));
}

#[test]
fn closest_ancestor() {
    let (mut dom, body, _div, span, _p, mut session) = setup();

    let handler = Closest;
    let result = handler
        .invoke(
            span,
            &[JsValue::String("body".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    match result {
        JsValue::ObjectRef(id) => {
            let (entity, _) = session
                .identity_map()
                .get(JsObjectRef::from_raw(id))
                .unwrap();
            assert_eq!(entity, body);
        }
        _ => panic!("expected ObjectRef"),
    }
}

#[test]
fn closest_none() {
    let (mut dom, _body, div, _span, _p, mut session) = setup();

    let handler = Closest;
    let result = handler
        .invoke(
            div,
            &[JsValue::String("article".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::Null);
}

#[test]
fn closest_skips_text() {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let text = dom.create_text_ownerless_fixture("hello");
    dom.append_child(div, text);
    let mut session = SessionCore::new();

    let handler = Closest;
    // Starting from text node, closest("div") should find the parent div.
    let result = handler
        .invoke(
            text,
            &[JsValue::String("div".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert!(matches!(result, JsValue::ObjectRef(_)));
}

// ---- shadow-pseudo rejection (CSS Scoping §3) ----

fn assert_rejects_shadow_pseudo<H: DomApiHandler>(handler: &H, pseudo: &str) {
    let (mut dom, _body, div, _span, _p, mut session) = setup();
    let err = handler
        .invoke(
            div,
            &[JsValue::String(pseudo.into())],
            &mut session,
            &mut dom,
        )
        .expect_err("shadow-scoped pseudo must throw outside a shadow tree");
    assert_eq!(err.kind, DomApiErrorKind::SyntaxError);
}

#[test]
fn matches_rejects_host_pseudo() {
    assert_rejects_shadow_pseudo(&Matches, ":host");
}

#[test]
fn matches_rejects_slotted_pseudo() {
    assert_rejects_shadow_pseudo(&Matches, "::slotted(span)");
}

#[test]
fn closest_rejects_host_pseudo() {
    assert_rejects_shadow_pseudo(&Closest, ":host");
}

#[test]
fn closest_rejects_slotted_pseudo() {
    assert_rejects_shadow_pseudo(&Closest, "::slotted(span)");
}

#[test]
fn closest_stops_at_non_element_parent() {
    // The ancestor walk must not climb past a non-Element parent —
    // this is how `closest()` honours shadow-tree boundaries
    // (`ShadowRoot` carries no `TagType`, so the walk from inside a
    // shadow tree does not reach the host).  Pinned at the dom-api
    // layer so a future refactor that drops the filter surfaces here
    // rather than only via VM-level integration tests.
    use elidex_ecs::ShadowRootMode;
    let mut dom = EcsDom::new();
    let mut host_attrs = Attributes::default();
    host_attrs.set("id", "host");
    let host = dom.create_element_ownerless_fixture("div", host_attrs);
    let shadow = dom
        .attach_shadow(host, ShadowRootMode::Open)
        .expect("attach_shadow");
    let inner = dom.create_element_ownerless_fixture("article", Attributes::default());
    assert!(dom.append_child(shadow, inner));
    let mut session = SessionCore::new();

    let self_match = Closest
        .invoke(
            inner,
            &[JsValue::String("article".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert!(matches!(self_match, JsValue::ObjectRef(_)));

    let cross_boundary = Closest
        .invoke(
            inner,
            &[JsValue::String("#host".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(cross_boundary, JsValue::Null);
}

#[test]
fn typed_endpoints_follow_removal_in_matches_and_closest() {
    let (mut dom, body, _, first, _, mut session) = setup();
    let second = dom.create_element_ownerless_fixture("span", Attributes::default());
    let child = dom.create_element_ownerless_fixture("i", Attributes::default());
    assert!(dom.append_child(body, second));
    assert!(dom.append_child(second, child));
    let args = [JsValue::String("span:first-of-type".into())];
    let wrapper =
        session.get_or_create_wrapper(second, elidex_script_session::ComponentKind::Element);
    for expected in [false, true] {
        if expected {
            assert!(dom.remove_child(body, first));
        }
        assert_eq!(
            Matches
                .invoke(second, &args, &mut session, &mut dom)
                .unwrap(),
            JsValue::Bool(expected)
        );
        assert_eq!(
            Closest
                .invoke(child, &args, &mut session, &mut dom)
                .unwrap(),
            if expected {
                JsValue::ObjectRef(wrapper.to_raw())
            } else {
                JsValue::Null
            }
        );
    }
    for name in [":first-of-type", ":last-of-type", ":only-of-type"] {
        let args = [JsValue::String(name.into())];
        assert_eq!(
            Matches
                .invoke(first, &args, &mut session, &mut dom)
                .unwrap(),
            JsValue::Bool(true)
        );
        let result = Closest
            .invoke(first, &args, &mut session, &mut dom)
            .unwrap();
        let wrapper =
            session.get_or_create_wrapper(first, elidex_script_session::ComponentKind::Element);
        assert_eq!(result, JsValue::ObjectRef(wrapper.to_raw()));
    }
}

#[test]
fn selector_is_and_selector_where_retained_branches_and_closest() {
    let (mut dom, body, _, span, _, mut session) = setup();
    for (css, hit) in [
        (":is(span,:unknown)", true),
        (":where(span,:unknown)", true),
        (":where()", false),
        (":where(span,::slotted(*))", true),
        (":where(span,:host junk())", true),
        (":where(::slotted(*))", false),
        (":is()", false),
        (":is(span,::slotted(*))", true),
        (":is(span,:host junk())", true),
        (":is(::slotted(*))", false),
    ] {
        let args = [JsValue::String(css.into())];
        assert_eq!(
            Matches.invoke(span, &args, &mut session, &mut dom).unwrap(),
            JsValue::Bool(hit),
            "{css}"
        );
        let closest = Closest.invoke(span, &args, &mut session, &mut dom).unwrap();
        if hit {
            let JsValue::ObjectRef(id) = closest else {
                panic!("{css}")
            };
            assert_eq!(
                session
                    .identity_map()
                    .get(JsObjectRef::from_raw(id))
                    .unwrap()
                    .0,
                span
            );
        } else {
            assert_eq!(closest, JsValue::Null);
        }
    }
    for css in [":is(body,:unknown)", ":where(body,:unknown)"] {
        let result = Closest
            .invoke(span, &[JsValue::String(css.into())], &mut session, &mut dom)
            .unwrap();
        let JsValue::ObjectRef(id) = result else {
            panic!("expected ancestor")
        };
        assert_eq!(
            session
                .identity_map()
                .get(JsObjectRef::from_raw(id))
                .unwrap()
                .0,
            body
        );
    }
}
