use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_plugin::DomString;

use crate::selector::Key;
use crate::{parse_single_rule, parse_stylesheet, Origin, Stylesheet};

fn sheet(selectors: &[&str]) -> Stylesheet {
    let css = format!("{} {{}}", selectors.join(" {} "));
    let sheet = parse_stylesheet(&css, Origin::Author);
    assert_eq!(sheet.rules.len(), selectors.len(), "every selector parses");
    sheet
}

fn element(dom: &mut EcsDom, tag: &str, attrs: &[(&str, DomString)]) -> Entity {
    let mut list = Attributes::default();
    for (name, value) in attrs {
        list.set(*name, value.clone());
    }
    dom.create_element_ownerless_fixture(tag, list)
}

#[test]
fn a_key_is_a_condition_on_the_subject_itself() {
    let table = [
        ("#a", Some(Key::Id("a"))),
        ("p.b#a", Some(Key::Id("a"))),
        (".b", Some(Key::Class("b"))),
        ("p.B", Some(Key::Class("B"))),
        ("P", Some(Key::Type("p"))),
        ("p::before", Some(Key::Type("p"))),
        (".b:not(.c)", Some(Key::Class("b"))),
        ("p:is(#a, .b)", Some(Key::Type("p"))),
        ("#a > .b p", Some(Key::Type("p"))),
        ("#a + *", None),
        ("#a ~ [title]", None),
        ("#a :hover", None),
        (":is(.b)", None),
        (":where(#a)", None),
        (":not(.b)", None),
        (":nth-child(1 of .b)", None),
        ("::before", None),
        (":host", None),
        ("p:host", None),
        (":host(.b) p", None),
        ("::slotted(.b)", None),
    ];
    for (selector, key) in table {
        let sheet = sheet(&[selector]);
        assert_eq!(sheet.rules[0].selectors[0].key(), key, "{selector}");
    }
}

#[test]
fn every_selector_of_a_list_is_registered() {
    let sheet = sheet(&["#x, .b", ".b, .b:hover", "i, *", "#x, #y"]);
    let mut dom = EcsDom::new();
    let b = element(&mut dom, "p", &[("class", "b".into())]);
    let y = element(&mut dom, "p", &[("id", "y".into())]);
    assert_eq!(sheet.candidates(b, &dom), [0, 1, 2]);
    assert_eq!(sheet.candidates(y, &dom), [2, 3]);
}

#[test]
fn the_question_reads_values_as_the_matcher_does() {
    let sheet = sheet(&[".a", ".b", ".A", "#a", "#A", "div", "p", "*"]);
    let mut dom = EcsDom::new();
    let mut ask = |tag: &str, attrs: &[(&str, DomString)]| {
        let entity = element(&mut dom, tag, attrs);
        let found = sheet.candidates(entity, &dom);
        for (position, rule) in sheet.rules.iter().enumerate() {
            assert_eq!(
                found.contains(&position),
                rule.selectors[0].matches(entity, &dom),
                "{} on {tag} {attrs:?}",
                rule.selector_text
            );
        }
        found
    };
    assert_eq!(ask("div", &[]), [5, 7]);
    assert_eq!(
        ask("p", &[("class", " b\t\na\u{c}b ".into())]),
        [0, 1, 6, 7]
    );
    assert_eq!(
        ask("p", &[("class", "A".into()), ("id", "A".into())]),
        [2, 4, 6, 7]
    );
    assert_eq!(ask("p", &[("class", "a a b a".into())]), [0, 1, 6, 7]);
    assert_eq!(ask("p", &[("id", " a".into())]), [6, 7]);
    let unpaired = DomString::from_units(vec![97, 32, 0xd800, 32, 98]);
    assert_eq!(ask("p", &[("class", unpaired.clone())]), [0, 1, 6, 7]);
    assert_eq!(ask("p", &[("id", unpaired)]), [6, 7]);
    let text = dom.create_text_ownerless_fixture("a");
    assert_eq!(sheet.candidates(text, &dom), [7]);
}

#[test]
fn an_edit_moves_the_candidates() {
    let mut sheet = sheet(&[".b"]);
    let mut dom = EcsDom::new();
    let a = element(&mut dom, "p", &[("class", "a".into())]);
    let mut next = 100;
    assert!(sheet.candidates(a, &dom).is_empty());

    let rule = |css| parse_single_rule(css).unwrap();
    sheet.insert_style(1, rule(".a {}"), &mut next);
    assert_eq!(sheet.candidates(a, &dom), [1], "append");
    sheet.insert_style(0, rule(".b {}"), &mut next);
    assert_eq!(sheet.candidates(a, &dom), [2], "insert before");
    sheet
        .insert_rule_at(None, 0, "@media all { .a {} .b {} }", &mut next)
        .unwrap();
    assert_eq!(sheet.candidates(a, &dom), [0, 4], "insert a group");
    let group = sheet.remove_rule_at(None, 0).unwrap();
    assert_eq!(sheet.candidates(a, &dom), [2], "remove");
    assert_eq!(group.candidates(a, &dom), [0], "the part removed");

    let b = sheet.rules()[0].rule_id;
    assert!(sheet.set_selector_text(b, ".x, .a"));
    assert_eq!(sheet.candidates(a, &dom), [0, 2], "selectorText");
    assert!(!sheet.set_selector_text(b, ".x, .a"));
    assert!(!sheet.set_selector_text(u64::MAX, ".a"));
    assert_eq!(sheet.clone().candidates(a, &dom), [0, 2]);
}
