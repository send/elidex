//! `:checked` and `:indeterminate` (HTML §4.16.3).

use super::*;
use elidex_ecs::Namespace;
use elidex_form_core::FormControlState;

/// An element with these attributes, and a [`FormControlState`] if it is a control.
fn with_state(dom: &mut EcsDom, tag: &str, attrs: &[(&str, &str)]) -> Entity {
    let mut attributes = Attributes::default();
    for (name, value) in attrs {
        attributes.set(*name, *value);
    }
    let state = FormControlState::from_element(tag, &attributes);
    let entity = dom.create_element_ownerless_fixture(tag, attributes);
    if let Some(state) = state {
        dom.world_mut().insert_one(entity, state).unwrap();
    }
    entity
}

#[test]
fn checked_reads_the_state_of_a_check_box_or_a_radio_button() {
    let mut dom = EcsDom::new();
    let sel = parse_sel(":checked").unwrap();
    for (kind, matches) in [("checkbox", true), ("radio", true), ("text", false)] {
        let input = with_state(&mut dom, "input", &[("type", kind)]);
        assert!(!sel.matches(input, &dom), "{kind}");
        dom.world_mut()
            .get::<&mut FormControlState>(input)
            .unwrap()
            .checked = true;
        assert_eq!(sel.matches(input, &dom), matches, "{kind}");
    }
    let button = with_state(&mut dom, "button", &[("checked", "")]);
    assert!(!sel.matches(button, &dom));
}

#[test]
fn indeterminate_reads_the_state_of_a_check_box_without_a_switch() {
    let mut dom = EcsDom::new();
    let sel = parse_sel(":indeterminate").unwrap();
    for (kind, matches) in [("checkbox", true), ("radio", false), ("text", false)] {
        let input = with_state(&mut dom, "input", &[("type", kind)]);
        assert!(!sel.matches(input, &dom), "{kind}");
        dom.world_mut()
            .get::<&mut FormControlState>(input)
            .unwrap()
            .indeterminate = true;
        assert_eq!(sel.matches(input, &dom), matches, "{kind}");
        assert!(dom.set_attribute(input, "switch", "").did_set);
        assert!(!sel.matches(input, &dom), "{kind}");
    }
}

#[test]
fn a_progress_and_an_option_match_by_an_attribute_in_the_html_namespace() {
    for (tag, attribute, selector, with) in [
        ("progress", "value", ":indeterminate", false),
        ("option", "selected", ":checked", true),
    ] {
        let mut dom = EcsDom::new();
        let sel = parse_sel(selector).unwrap();
        let bare = with_state(&mut dom, tag, &[]);
        let set = with_state(&mut dom, tag, &[(attribute, "")]);
        assert_eq!(sel.matches(set, &dom), with, "{tag}");
        assert_eq!(sel.matches(bare, &dom), !with, "{tag}");
        for entity in [bare, set] {
            dom.world_mut().insert_one(entity, Namespace::Svg).unwrap();
            assert!(!sel.matches(entity, &dom), "{tag}");
        }
    }
}
