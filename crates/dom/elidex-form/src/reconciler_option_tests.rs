use super::*;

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
        with_fcs(dom, select, |state| {
            assert_eq!(state.options[0].text, label);
            assert!(state.options[0].selected);
            assert_eq!(state.selected_index, 0);
            assert_eq!(state.value, "submitted");
        });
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
    crate::select_option(
        &mut dom.world().get::<&mut FormControlState>(select).unwrap(),
        1,
    );
    let check = |dom: &EcsDom, labels: [&str; 2]| {
        with_fcs(dom, select, |s| {
            assert_eq!(
                [s.options[0].text.as_str(), s.options[1].text.as_str()],
                labels
            );
            assert_eq!(s.selected_index, 1);
            assert!(s.options[1].selected);
            assert_eq!(s.value, "second");
        });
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
        with_fcs(dom, select, |state| {
            assert_eq!(state.options[0].text, label);
            assert_eq!(state.selected_index, 0);
            assert_eq!(state.value, "submitted");
        });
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
    crate::select_option(
        &mut dom.world().get::<&mut FormControlState>(select).unwrap(),
        1,
    );
    let option = dom.child_list_uncapped(select)[1];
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
        with_fcs(&dom, select, |s| {
            assert_eq!(s.options[1].text, expected);
            assert_eq!(s.selected_index, 1);
            assert!(s.options[1].selected);
            assert_eq!(s.value, "second");
        });
    }
}
