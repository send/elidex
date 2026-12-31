use super::*;

fn shown(dom: &EcsDom, option: Entity) -> String {
    crate::with_option_label(dom, option, str::to_owned)
}

fn chosen(dom: &EcsDom, select: Entity) -> (i32, elidex_plugin::DomString) {
    (
        crate::select_selected_index(dom, select),
        crate::select_get_value(dom, select),
    )
}

#[test]
fn option_label_after_split_and_replace_data() {
    let (mut dom, select) = setup("select", &[]);
    let option = dom.create_element_ownerless_fixture("option", Attributes::default());
    dom.set_attribute(option, "value", "submitted");
    let text = dom.create_text_ownerless_fixture("ab");
    assert!(dom.append_child(option, text));
    assert!(dom.append_child(select, option));
    crate::init_form_controls(&mut dom);
    let check = |dom: &EcsDom, label: &str| {
        assert_eq!(shown(dom, option), label);
        assert_eq!(chosen(dom, select), (0, "submitted".into()));
    };
    check(&dom, "ab");
    let (tail, _) =
        elidex_dom_api::char_data::split_text::split_text_at_offset(text, 1, &mut dom).unwrap();
    check(&dom, "ab");
    assert_eq!(dom.replace_text_data(tail, 0, 1, &"c".into()), Some(1));
    check(&dom, "ac");
}

#[test]
fn moving_a_subtree_refreshes_both_option_labels() {
    let (mut dom, select) = setup("select", &[]);
    let options = ["first", "second"].map(|value| {
        let node = dom.create_element_ownerless_fixture("option", Attributes::default());
        dom.set_attribute(node, "value", value);
        assert!(dom.append_child(select, node));
        node
    });
    let wrapper = dom.create_element_ownerless_fixture("span", Attributes::default());
    let img = dom.create_element_ownerless_fixture("img", Attributes::default());
    dom.set_attribute(img, "alt", "picture");
    assert!(dom.append_child(wrapper, img));
    crate::init_form_controls(&mut dom);
    elidex_form_core::set_selected_index(&mut dom, select, 1);
    let check = |dom: &EcsDom, labels: [&str; 2]| {
        assert_eq!(options.map(|option| shown(dom, option)), labels);
        assert_eq!(chosen(dom, select), (1, "second".into()));
    };
    assert!(dom.append_child(options[1], wrapper));
    check(&dom, ["", "picture"]);
    assert!(dom.append_child(options[0], wrapper));
    check(&dom, ["picture", ""]);
    assert!(dom.remove_child(options[0], wrapper));
    check(&dom, ["", ""]);
}

#[test]
fn nested_image_alt_changes_refresh_the_selected_option_label() {
    let (mut dom, select) = setup("select", &[]);
    let option = dom.create_element_ownerless_fixture("option", Attributes::default());
    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    let img = dom.create_element_ownerless_fixture("img", Attributes::default());
    dom.set_attribute(option, "value", "submitted");
    dom.set_attribute(img, "alt", "before");
    assert!(dom.append_child(span, img));
    assert!(dom.append_child(option, span));
    assert!(dom.append_child(select, option));
    crate::init_form_controls(&mut dom);
    let check = |dom: &EcsDom, label: &str| {
        assert_eq!(shown(dom, option), label);
        assert_eq!(chosen(dom, select), (0, "submitted".into()));
    };
    check(&dom, "before");
    dom.set_attribute(img, "alt", "after");
    check(&dom, "after");
    dom.set_attribute(span, "alt", "ignored");
    dom.set_attribute(img, "title", "ignored");
    check(&dom, "after");
    dom.set_attribute(option, "label", "explicit");
    dom.set_attribute(img, "alt", "latest");
    check(&dom, "explicit");
    dom.remove_attribute(option, "label");
    check(&dom, "latest");
    dom.remove_attribute(img, "alt");
    check(&dom, "");
}

#[test]
fn option_label_changes_update_only_the_rendered_label() {
    let (mut dom, select) = setup("select", &[]);
    for name in ["first", "second"] {
        let option = dom.create_element_ownerless_fixture("option", Attributes::default());
        dom.set_attribute(option, "label", "initial");
        let text = dom.create_text_ownerless_fixture(name);
        assert!(dom.append_child(option, text));
        assert!(dom.append_child(select, option));
    }
    crate::init_form_controls(&mut dom);
    elidex_form_core::set_selected_index(&mut dom, select, 1);
    let option = dom.children(select)[1];
    // This checks the display label (HTML §§15.5.16 and 4.10.10).
    // Both an empty and a missing attribute reveal "second" here.
    // The IDL label getter would return "" for Some("").
    for (label, expected) in [
        (Some("updated"), "updated"),
        (Some(""), "second"),
        (Some("again"), "again"),
        (None, "second"),
    ] {
        if let Some(value) = label {
            dom.set_attribute(option, "label", value);
        } else {
            dom.remove_attribute(option, "label");
        }
        assert_eq!(shown(&dom, option), expected);
        assert_eq!(chosen(&dom, select), (1, "second".into()));
    }
}

#[test]
fn an_option_keeps_a_label_only_in_a_list_of_options() {
    let (mut dom, select) = setup("select", &[]);
    crate::init_form_controls(&mut dom);
    let kept = |dom: &EcsDom, option| dom.world().get::<&crate::OptionLabel>(option).is_ok();
    let option = dom.create_element_ownerless_fixture("option", Attributes::default());
    let nested = dom.create_element_ownerless_fixture("option", Attributes::default());
    let text = dom.create_text_ownerless_fixture("a");
    assert!(dom.append_child(nested, text));
    assert!(dom.append_child(option, nested));
    assert!(!kept(&dom, option) && !kept(&dom, nested));

    assert!(dom.append_child(select, option));
    assert!(kept(&dom, option) && !kept(&dom, nested));
    assert_eq!(shown(&dom, option), "a");
    assert_eq!(dom.replace_text_data(text, 1, 0, &"b".into()), Some(1));
    assert_eq!(shown(&dom, option), "ab");

    assert!(dom.remove_child(select, option));
    assert!(!kept(&dom, option));
    assert_eq!(dom.replace_text_data(text, 0, 1, &"".into()), Some(1));
    assert_eq!(shown(&dom, option), "b");
}
