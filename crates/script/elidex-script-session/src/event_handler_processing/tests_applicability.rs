//! EH-attrs-at-creation T3-a: unit cells U-T8, U-A1 to U-A3 (plan
//! `docs/plans/2026-11-eh-attrs-t3a-applicability.md` §6.2) — a name is
//! processed only if it is an event handler content attribute of its element
//! (WHATWG HTML §8.1.8.1 Event handlers, attribute change steps step 1,
//! local-name half; §8.1.8.2; SVG2 §15.8; MathML Core §2.1.4).
//!
//! U-T8 reads each target from `determine_event_handler_target`; its insertion
//! leg expects nothing for a Window-delegating pair (T3 memo D-T7,
//! `docs/plans/2026-10-eh-attrs-t3-target-determination.md`).

use elidex_ecs::{EcsDom, Entity, MutationEvent, Namespace};
use elidex_plugin::{EngineMode, SpecLevelPolicy};

use super::test_support::{
    activate, append, compat, elem, entry, foreign_elem, install, is_marked, page, raw, Entry,
};
use super::tests_insertion_and_write::REFLECTING_LITERAL;
use super::{
    determine_event_handler_target, event_handler_content_attribute_row,
    process_before_handler_write, set_inline_handler, ActiveDocument,
};
use crate::{EventHandlerAttributeConsumer, HandlerScope, EVENT_HANDLER_ATTRS};

#[derive(Clone, Copy, Debug)]
enum Kind {
    HtmlBody,
    HtmlFrameset,
    HtmlDiv,
    SvgBody,
    SvgRect,
    MathBody,
    MathFrameset,
    MathMi,
}

const KINDS: [Kind; 8] = [
    Kind::HtmlBody,
    Kind::HtmlFrameset,
    Kind::HtmlDiv,
    Kind::SvgBody,
    Kind::SvgRect,
    Kind::MathBody,
    Kind::MathFrameset,
    Kind::MathMi,
];

/// D-T8's table, written from the spec rows (plan §0.4), not from the predicate.
fn expected(kind: Kind, scope: HandlerScope) -> bool {
    let global = matches!(scope, HandlerScope::Global | HandlerScope::DocumentElement);
    match kind {
        Kind::SvgBody | Kind::SvgRect => true,
        // MathML kinds (not HTML body/frameset, not SVG) and HTML div (not body/frameset) share one ground: global scope only.
        Kind::MathBody | Kind::MathFrameset | Kind::MathMi | Kind::HtmlDiv => global,
        Kind::HtmlBody | Kind::HtmlFrameset => global || scope == HandlerScope::Window,
    }
}

fn make(dom: &mut EcsDom, kind: Kind, attrs: &[(&str, &str)]) -> Entity {
    match kind {
        Kind::HtmlBody => elem(dom, "body", attrs),
        Kind::HtmlFrameset => elem(dom, "frameset", attrs),
        Kind::HtmlDiv => elem(dom, "div", attrs),
        Kind::SvgBody => foreign_elem(dom, "body", Namespace::Svg, attrs),
        Kind::SvgRect => foreign_elem(dom, "rect", Namespace::Svg, attrs),
        Kind::MathBody => foreign_elem(dom, "body", Namespace::MathMl, attrs),
        Kind::MathFrameset => foreign_elem(dom, "frameset", Namespace::MathMl, attrs),
        Kind::MathMi => foreign_elem(dom, "mi", Namespace::MathMl, attrs),
    }
}

/// A fresh DOM with a page (its `body` is returned) and a Window, and no
/// dispatcher.
fn bare_dom() -> (EcsDom, Entity, ActiveDocument) {
    let mut dom = EcsDom::new();
    let (doc, body) = page(&mut dom);
    let active = activate(&mut dom, doc);
    (dom, body, active)
}

fn attribute_change(
    dom: &mut EcsDom,
    node: Entity,
    name: &str,
    old_value: Option<&str>,
    new_value: Option<&str>,
    policy: SpecLevelPolicy,
    active: ActiveDocument,
) {
    EventHandlerAttributeConsumer::with_policy(policy, Some(active)).handle(
        &MutationEvent::AttributeChange {
            node,
            name: &name.into(),
            old_value: old_value.map(elidex_plugin::DomString::from).as_ref(),
            new_value: new_value.map(elidex_plugin::DomString::from).as_ref(),
        },
        dom,
    );
}

// ---- U-T8 (red; full enumeration): D-T8's table over every table row x element class ----
#[test]
fn u_t8_applicability_table_is_complete_and_applied_by_every_reader() {
    for &(name, scope) in EVENT_HANDLER_ATTRS {
        let event_type = &name[2..];
        for kind in KINDS {
            let want = expected(kind, scope);
            let ctx = format!("{kind:?} x {name} ({scope:?})");
            // The handler is wired iff applicable.
            let set_expect = if want { raw("X") } else { Entry::Absent };

            // The lookup's value: the row iff applicable.
            {
                let (mut dom, _, _) = bare_dom();
                let el = make(&mut dom, kind, &[]);
                assert_eq!(
                    event_handler_content_attribute_row(&dom, el, name),
                    want.then_some((event_type, scope)),
                    "row: {ctx}"
                );
            }

            // (i) an AttributeChange set through the consumer; fresh DOM.
            {
                let (mut dom, _, active) = bare_dom();
                let el = make(&mut dom, kind, &[]);
                let target = determine_event_handler_target(&dom, el, name, Some(active))
                    .expect("the active document's element has a target");
                attribute_change(&mut dom, el, name, None, Some("X"), compat(), active);
                assert_eq!(
                    entry(&dom, target, event_type),
                    set_expect,
                    "(i) set: {ctx}"
                );
            }

            // (ii) a first insertion of an element carrying the attribute; fresh DOM.
            {
                let (mut dom, body, active) = bare_dom();
                install(&mut dom, compat(), Some(active));
                let el = make(&mut dom, kind, &[(name, "X")]);
                append(&mut dom, body, el);
                // A Window-delegating pair is not delivered at an insertion.
                let delegating = matches!(kind, Kind::HtmlBody | Kind::HtmlFrameset)
                    && (scope == HandlerScope::Window || REFLECTING_LITERAL.contains(&name));
                let on_element = if want && !delegating {
                    raw("X")
                } else {
                    Entry::Absent
                };
                assert_eq!(
                    (
                        entry(&dom, el, event_type),
                        entry(&dom, active.window, event_type)
                    ),
                    (on_element, Entry::Absent),
                    "(ii) insertion: (element, Window): {ctx}"
                );
            }

            // (iii) a removal: a handler placed by other means is cleared iff applicable.
            {
                let (mut dom, _, active) = bare_dom();
                let el = make(&mut dom, kind, &[]);
                let target = determine_event_handler_target(&dom, el, name, Some(active))
                    .expect("the active document's element has a target");
                set_inline_handler(target, event_type, "X".into(), &mut dom);
                assert_eq!(
                    entry(&dom, target, event_type),
                    raw("X"),
                    "(iii) control: {ctx}"
                );
                attribute_change(&mut dom, el, name, Some("X"), None, compat(), active);
                let expect = if want { Entry::Absent } else { raw("X") };
                assert_eq!(
                    entry(&dom, target, event_type),
                    expect,
                    "(iii) removal: {ctx}"
                );
            }
        }
    }
}

// ---- U-T8 (the lookup's first step): an entity that is not an element has no row ----
#[test]
fn u_t8_non_element_has_no_row() {
    let mut dom = EcsDom::new();
    let (doc, body) = page(&mut dom);
    let text = dom.create_text_with_owner("x", dom.node_document_for_new_nodes(body));
    for &(name, _) in EVENT_HANDLER_ATTRS {
        for (node, what) in [(doc, "Document"), (text, "Text")] {
            assert_eq!(
                event_handler_content_attribute_row(&dom, node, name),
                None,
                "{what} x {name}"
            );
        }
    }
}

// ---- U-A1 (red; AP-8, D-T8 (b)): a non-applicable name does not count toward the D-8 restriction ----
#[test]
fn u_a1_non_applicable_name_does_not_defeat_the_write_entry() {
    let (mut dom, _, active) = bare_dom();
    let d = elem(&mut dom, "div", &[("onclick", "A"), ("onhashchange", "B")]);
    process_before_handler_write(&mut dom, d, "onclick", compat(), Some(active));
    assert!(is_marked(&dom, d), "processed at the write: marked");
    assert_eq!(entry(&dom, d, "click"), raw("A"));
    assert_eq!(entry(&dom, d, "hashchange"), Entry::Absent);
}

// ---- U-A2 (red; AP-7, B3xB5): an element whose only handler-named attribute is not its own is not marked ----
#[test]
fn u_a2_element_with_only_non_applicable_names_is_not_marked() {
    let (mut dom, body, active) = bare_dom();
    install(&mut dom, compat(), Some(active));
    let d = elem(&mut dom, "div", &[("onhashchange", "B")]);
    append(&mut dom, body, d);
    assert!(!is_marked(&dom, d), "AP-7: not marked");
    assert_eq!(entry(&dom, d, "hashchange"), Entry::Absent);
}

// ---- U-A3 (guard; B3xB6): applicability precedes the policy filter and the mark's count ----
#[test]
fn u_a3_div_onstorage_is_neither_wired_nor_marked_under_either_policy() {
    for mode in [EngineMode::BrowserCore, EngineMode::BrowserCompat] {
        let policy = mode.spec_level_policy();
        // First insertion.
        let (mut dom, body, active) = bare_dom();
        install(&mut dom, policy, Some(active));
        let d = elem(&mut dom, "div", &[("onstorage", "X")]);
        append(&mut dom, body, d);
        assert!(!is_marked(&dom, d), "{mode:?}: insertion: not marked");
        assert_eq!(entry(&dom, d, "storage"), Entry::Absent, "{mode:?}");
        // An AttributeChange.
        let (mut dom, _, active) = bare_dom();
        let d = elem(&mut dom, "div", &[]);
        attribute_change(&mut dom, d, "onstorage", None, Some("X"), policy, active);
        assert!(!is_marked(&dom, d), "{mode:?}: set: not marked");
        assert_eq!(entry(&dom, d, "storage"), Entry::Absent, "{mode:?}");
    }
}
