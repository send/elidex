use super::*;
use crate::FormControlKind;
use elidex_ecs::{EcsDom, Namespace, NewNodeOwner};

fn make_select_dom() -> (EcsDom, Entity) {
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ownerless_fixture("select", Attributes::default());

    for (text, val) in [("Red", "r"), ("Green", "g"), ("Blue", "b")] {
        let opt = dom.create_element_ownerless_fixture("option", {
            let mut a = Attributes::default();
            a.set("value", val);
            a
        });
        let tn = dom.create_text_ownerless_fixture(text);
        let _ = dom.append_child(opt, tn);
        let _ = dom.append_child(sel, opt);
    }
    (dom, sel)
}

#[test]
fn option_generated_text_and_display_label_are_separate_from_value() {
    let (mut dom, select) = make_select_dom();
    let doc = dom.create_document_root();
    assert!(dom.append_child(doc, select));
    let option = dom.first_child_with_tag(select, "option").unwrap();
    dom.remove_attribute(option, "value");
    dom.set_attribute(option, "label", "Display");
    assert_eq!(option_text(&dom, option), "Red");
    let css = elidex_css::parse_stylesheet(
        "option::before { content: 'generated' }",
        elidex_css::Origin::Author,
    );
    elidex_style::resolve_styles(&mut dom, &[&css], elidex_plugin::Size::new(800.0, 600.0));
    assert!(dom.children_iter(option).any(|c| dom
        .world()
        .get::<&elidex_ecs::PseudoElementMarker>(c)
        .is_ok()));
    assert_eq!(option_text(&dom, option), "Red");
    assert_eq!(option_value_string(&dom, option), "Red");
    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    init_select_options(&dom, select, &mut state);
    assert_eq!(state.options[0].text, "Display");
    assert_eq!(state.value, "Red");
}

#[test]
fn display_fallback_includes_image_alt_only_for_rendering() {
    let (mut dom, select) = make_select_dom();
    let option = dom.first_child_with_tag(select, "option").unwrap();
    dom.remove_attribute(option, "value");
    let img = dom.create_element_ownerless_fixture("img", Attributes::default());
    dom.set_attribute(img, "alt", " image ");
    assert!(dom.append_child(option, img));
    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    init_select_options(&dom, select, &mut state);
    // The display label includes the image alternative (§15.5.16).
    // HTML §4.10.10 uses includeAltText = false for text and fallback value.
    assert_eq!(state.options[0].text, "Red image");
    assert_eq!(option_text(&dom, option), "Red");
    assert_eq!(option_value_string(&dom, option), "Red");
    assert_eq!(state.value, "Red");
}

#[test]
fn init_select_collects_options() {
    let (dom, sel) = make_select_dom();
    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    init_select_options(&dom, sel, &mut state);
    assert_eq!(state.options.len(), 3);
    assert_eq!(state.options[0].text, "Red");
    assert_eq!(state.options[0].value, "r");
    assert_eq!(state.selected_index, 0);
    assert_eq!(state.value, "r");
}

#[test]
fn init_select_ignores_inter_option_whitespace() {
    // §11.3 whitespace unify: a parsed indented <select> carries whitespace
    // text nodes between its <option>s. Option collection is element-filtered
    // (`has_tag(c, "option")`), so those whitespace nodes are correctly skipped
    // — the option set is unchanged from the whitespace-free tree.
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ownerless_fixture("select", Attributes::default());
    let lead = dom.create_text_ownerless_fixture("\n  ");
    let _ = dom.append_child(sel, lead);
    for (text, val) in [("Red", "r"), ("Green", "g")] {
        let mut a = Attributes::default();
        a.set("value", val);
        let opt = dom.create_element_ownerless_fixture("option", a);
        let tn = dom.create_text_ownerless_fixture(text);
        let _ = dom.append_child(opt, tn);
        let _ = dom.append_child(sel, opt);
        let ws = dom.create_text_ownerless_fixture("\n  ");
        let _ = dom.append_child(sel, ws);
    }
    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    init_select_options(&dom, sel, &mut state);
    assert_eq!(
        state.options.len(),
        2,
        "whitespace text nodes between options must not be collected as options"
    );
    assert_eq!(state.options[0].text, "Red");
    assert_eq!(state.options[1].text, "Green");
    assert_eq!(state.selected_index, 0);
}

#[test]
fn select_option_changes_value() {
    let (dom, sel) = make_select_dom();
    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    init_select_options(&dom, sel, &mut state);
    select_option(&mut state, 2);
    assert_eq!(state.selected_index, 2);
    assert_eq!(state.value, "b");
}

#[test]
fn navigate_select_stops_at_end() {
    let (dom, sel) = make_select_dom();
    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    init_select_options(&dom, sel, &mut state);
    select_option(&mut state, 2);
    // At the last option, forward navigation should not wrap.
    assert!(!navigate_select(&mut state, true));
    assert_eq!(state.selected_index, 2);
}

#[test]
fn navigate_select_stops_at_start() {
    let (dom, sel) = make_select_dom();
    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    init_select_options(&dom, sel, &mut state);
    select_option(&mut state, 0);
    // At the first option, backward navigation should not wrap.
    assert!(!navigate_select(&mut state, false));
    assert_eq!(state.selected_index, 0);
}

#[test]
fn selected_attribute_respected() {
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ownerless_fixture("select", Attributes::default());
    for (text, selected) in [("A", false), ("B", true), ("C", false)] {
        let mut a = Attributes::default();
        if selected {
            a.set("selected", "");
        }
        let opt = dom.create_element_ownerless_fixture("option", a);
        let tn = dom.create_text_ownerless_fixture(text);
        let _ = dom.append_child(opt, tn);
        let _ = dom.append_child(sel, opt);
    }
    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    init_select_options(&dom, sel, &mut state);
    assert_eq!(state.selected_index, 1);
}

#[test]
fn optgroup_options() {
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ownerless_fixture("select", Attributes::default());
    let mut g_attrs = Attributes::default();
    g_attrs.set("label", "Fruits");
    let grp = dom.create_element_ownerless_fixture("optgroup", g_attrs);
    let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
    let tn = dom.create_text_ownerless_fixture("Apple");
    let _ = dom.append_child(opt, tn);
    let _ = dom.append_child(grp, opt);
    let _ = dom.append_child(sel, grp);

    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    init_select_options(&dom, sel, &mut state);
    assert_eq!(state.options.len(), 1);
    // The first element child is an option, so the label attribute
    // supplies the group name (HTML §4.10.9, step 2).
    assert_eq!(state.options[0].group.as_deref(), Some("Fruits"));
}

#[test]
fn disabled_option_skipped_in_navigation() {
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ownerless_fixture("select", Attributes::default());
    let opt1 = dom.create_element_ownerless_fixture("option", Attributes::default());
    let tn1 = dom.create_text_ownerless_fixture("A");
    let _ = dom.append_child(opt1, tn1);
    let _ = dom.append_child(sel, opt1);

    let mut da = Attributes::default();
    da.set("disabled", "");
    let opt2 = dom.create_element_ownerless_fixture("option", da);
    let tn2 = dom.create_text_ownerless_fixture("B");
    let _ = dom.append_child(opt2, tn2);
    let _ = dom.append_child(sel, opt2);

    let opt3 = dom.create_element_ownerless_fixture("option", Attributes::default());
    let tn3 = dom.create_text_ownerless_fixture("C");
    let _ = dom.append_child(opt3, tn3);
    let _ = dom.append_child(sel, opt3);

    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    init_select_options(&dom, sel, &mut state);
    assert!(navigate_select(&mut state, true));
    // Should skip disabled "B" and go to "C"
    assert_eq!(state.selected_index, 2);
}

#[test]
fn option_value_defaults_to_text() {
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ownerless_fixture("select", Attributes::default());
    let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
    let tn = dom.create_text_ownerless_fixture("Hello");
    let _ = dom.append_child(opt, tn);
    let _ = dom.append_child(sel, opt);

    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    init_select_options(&dom, sel, &mut state);
    assert_eq!(state.options[0].value, "Hello");
}

#[test]
fn empty_select() {
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ownerless_fixture("select", Attributes::default());
    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    init_select_options(&dom, sel, &mut state);
    assert!(state.options.is_empty());
    assert_eq!(state.selected_index, -1);
}

#[test]
fn navigate_empty_select() {
    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    assert!(!navigate_select(&mut state, true));
}

#[test]
fn select_negative_index() {
    let (dom, sel) = make_select_dom();
    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    init_select_options(&dom, sel, &mut state);
    select_option(&mut state, -1);
    assert_eq!(state.selected_index, -1);
    assert!(state.value.is_empty());
}

#[test]
fn multiple_select_no_auto_select() {
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ownerless_fixture("select", {
        let mut a = Attributes::default();
        a.set("multiple", "");
        a
    });
    let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
    let tn = dom.create_text_ownerless_fixture("A");
    let _ = dom.append_child(opt, tn);
    let _ = dom.append_child(sel, opt);

    let mut state = FormControlState::default();
    state.kind = FormControlKind::Select;
    state.multiple = true;
    init_select_options(&dom, sel, &mut state);
    // Multiple select should not auto-select.
    assert_eq!(state.selected_index, -1);
}

#[test]
fn disabled_optgroup_disables_children() {
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ownerless_fixture("select", Attributes::default());
    let mut g_attrs = Attributes::default();
    g_attrs.set("label", "G");
    g_attrs.set("disabled", "");
    let grp = dom.create_element_ownerless_fixture("optgroup", g_attrs);
    let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
    let tn = dom.create_text_ownerless_fixture("X");
    let _ = dom.append_child(opt, tn);
    let _ = dom.append_child(grp, opt);
    let _ = dom.append_child(sel, grp);

    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    init_select_options(&dom, sel, &mut state);
    // This snapshot includes the group's disabledness (HTML §4.10.10,
    // step 2.2). The option itself still lacks a disabled attribute.
    assert!(state.options[0].disabled);
}

#[test]
fn is_option_disabled_via_own_attribute() {
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("disabled", "");
    let opt = dom.create_element_ownerless_fixture("option", attrs);
    assert!(is_option_disabled(&dom, opt));
}

#[test]
fn is_option_disabled_via_optgroup_ancestor() {
    let mut dom = EcsDom::new();
    let mut grp_attrs = Attributes::default();
    grp_attrs.set("disabled", "");
    let grp = dom.create_element_ownerless_fixture("optgroup", grp_attrs);
    let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
    let _ = dom.append_child(grp, opt);
    assert!(is_option_disabled(&dom, opt));
}

#[test]
fn is_option_disabled_returns_false_when_neither_set() {
    let mut dom = EcsDom::new();
    let grp = dom.create_element_ownerless_fixture("optgroup", Attributes::default());
    let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
    let _ = dom.append_child(grp, opt);
    assert!(!is_option_disabled(&dom, opt));
}

#[test]
fn is_option_disabled_returns_false_for_non_option_tag() {
    // R9 M2 regression — defensive tag gate: a `<div disabled>`
    // (or any non-option) must not be reported as
    // option-disabled even though the attribute matches.
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("disabled", "");
    let div = dom.create_element_ownerless_fixture("div", attrs);
    assert!(!is_option_disabled(&dom, div));
}

#[test]
fn is_option_disabled_stops_at_select() {
    // HTML §4.10.10, disabledness step 2.1: a select ancestor ends
    // the search with false, as do hr, datalist and option. Whether
    // the select itself is disabled does not affect that decision.
    let mut dom = EcsDom::new();
    let mut sel_attrs = Attributes::default();
    sel_attrs.set("disabled", "");
    let sel = dom.create_element_ownerless_fixture("select", sel_attrs);
    let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
    let _ = dom.append_child(sel, opt);
    assert!(!is_option_disabled(&dom, opt));
}

// -- find_option_select tests (D-1 hoist target) ---------------

#[test]
fn find_option_select_direct_parent() {
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ownerless_fixture("select", Attributes::default());
    let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
    let _ = dom.append_child(sel, opt);
    assert_eq!(find_option_select(&dom, opt), Some(sel));
}

#[test]
fn find_option_select_via_optgroup() {
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ownerless_fixture("select", Attributes::default());
    let grp = dom.create_element_ownerless_fixture("optgroup", Attributes::default());
    let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
    let _ = dom.append_child(sel, grp);
    let _ = dom.append_child(grp, opt);
    assert_eq!(find_option_select(&dom, opt), Some(sel));
}

#[test]
fn find_option_select_through_arbitrary_wrapper() {
    // A div permits the walk to continue (HTML §4.10.10, nearest
    // ancestor select step 2). This fixture covers only that wrapper.
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ownerless_fixture("select", Attributes::default());
    let wrapper = dom.create_element_ownerless_fixture("div", Attributes::default());
    let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
    let _ = dom.append_child(sel, wrapper);
    let _ = dom.append_child(wrapper, opt);
    assert_eq!(find_option_select(&dom, opt), Some(sel));
}

#[test]
fn find_option_select_returns_none_for_detached() {
    let mut dom = EcsDom::new();
    let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
    assert_eq!(find_option_select(&dom, opt), None);
}

#[test]
fn find_option_select_returns_none_when_no_select_ancestor() {
    // Option attached to a non-select container (e.g. a stray
    // `<div>`) — `option.form` should return null.
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
    let _ = dom.append_child(div, opt);
    assert_eq!(find_option_select(&dom, opt), None);
}

/// Whether an option finds the select that it is in, with the elements of
/// `between` nested between the two, the outermost first.
fn finds_select_through(between: &[(&str, Namespace)]) -> bool {
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ownerless_fixture("select", Attributes::default());
    let mut parent = sel;
    for &(tag, namespace) in between {
        let node = dom.create_element_ns(
            tag,
            namespace,
            Attributes::default(),
            NewNodeOwner::ownerless_fixture(),
        );
        assert!(dom.append_child(parent, node));
        parent = node;
    }
    let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
    assert!(dom.append_child(parent, opt));
    let found = find_option_select(&dom, opt);
    assert!(found.is_none_or(|found| found == sel));
    found.is_some()
}

#[test]
fn an_element_that_ends_the_list_of_options_hides_the_select() {
    const HTML: Namespace = Namespace::Html;
    const SVG: Namespace = Namespace::Svg;
    for tag in ["datalist", "hr", "option", "selectedcontent"] {
        assert!(!finds_select_through(&[(tag, HTML)]), "{tag}");
        assert!(
            !finds_select_through(&[("div", HTML), (tag, HTML)]),
            "{tag}"
        );
        assert!(finds_select_through(&[(tag, SVG)]), "svg {tag}");
    }
    assert!(finds_select_through(&[("optgroup", HTML), ("div", HTML)]));
    assert!(!finds_select_through(&[
        ("optgroup", HTML),
        ("optgroup", HTML)
    ]));
    assert!(!finds_select_through(&[
        ("optgroup", HTML),
        ("div", HTML),
        ("optgroup", HTML)
    ]));
    assert!(finds_select_through(&[
        ("optgroup", HTML),
        ("optgroup", SVG)
    ]));
}

#[test]
fn a_foreign_select_has_no_options() {
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ns(
        "select",
        Namespace::Svg,
        Attributes::default(),
        NewNodeOwner::ownerless_fixture(),
    );
    let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
    assert!(dom.append_child(sel, opt));
    assert_eq!(find_option_select(&dom, opt), None);
}

/// The options of the control are those of HTML. An element of another namespace between
/// them and the control is no group.
#[test]
fn foreign_options_are_no_choices_and_foreign_groups_no_groups() {
    for foreign in [None, Some("option"), Some("optgroup")] {
        let mut dom = EcsDom::new();
        let [select, group, grouped, option] = ["select", "optgroup", "option", "option"]
            .map(|tag| dom.create_element_ownerless_fixture(tag, Attributes::default()));
        assert!(dom.append_child(select, group) && dom.append_child(group, grouped));
        assert!(dom.append_child(select, option));
        for (name, value) in [("label", "g"), ("disabled", "")] {
            assert!(dom.set_attribute(group, name, value).did_set);
        }
        let grouped_as = |label: Option<&str>| (grouped, label.map(str::to_owned), label.is_some());
        let alone = (option, None, false);
        let (element, expected) = match foreign {
            None => (None, vec![grouped_as(Some("g")), alone]),
            Some("option") => (Some(grouped), vec![alone]),
            Some(_) => (Some(group), vec![grouped_as(None), alone]),
        };
        if let Some(element) = element {
            dom.world_mut().insert_one(element, Namespace::Svg).unwrap();
        }
        let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
        init_select_options(&dom, select, &mut state);
        let found: Vec<_> = state
            .options
            .into_iter()
            .map(|option| (option.entity, option.group, option.disabled))
            .collect();
        assert_eq!(found, expected, "{foreign:?}");
    }
}

// -- select_uses_implicit_default tests (D-3 hoist target) -----

#[test]
fn implicit_default_true_for_default_select() {
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ownerless_fixture("select", Attributes::default());
    assert!(select_uses_implicit_default(&dom, sel));
}

#[test]
fn implicit_default_false_when_multiple() {
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("multiple", "");
    let sel = dom.create_element_ownerless_fixture("select", attrs);
    assert!(!select_uses_implicit_default(&dom, sel));
}

#[test]
fn implicit_default_false_when_size_gt_one() {
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("size", "5");
    let sel = dom.create_element_ownerless_fixture("select", attrs);
    assert!(!select_uses_implicit_default(&dom, sel));
}

#[test]
fn implicit_default_true_when_size_invalid() {
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("size", "0");
    let sel = dom.create_element_ownerless_fixture("select", attrs);
    assert!(select_uses_implicit_default(&dom, sel));
}

// -- shared test fixture (used across D-3 and D-4 hoist tests) -

/// Per-option spec for [`build_select`].  All fields default to
/// the absent / unset state; tests opt in to the aspects they
/// need (`marked`, `valued`, free-form struct literal).
#[derive(Default)]
struct TestOpt {
    selected: bool,
    disabled: bool,
    value_attr: Option<&'static str>,
    text: Option<&'static str>,
}

impl TestOpt {
    fn marked(selected: bool, disabled: bool) -> Self {
        Self {
            selected,
            disabled,
            ..Default::default()
        }
    }
    fn valued(value_attr: &'static str) -> Self {
        Self {
            value_attr: Some(value_attr),
            ..Default::default()
        }
    }
}

fn build_select(sel_attrs: Attributes, opts: &[TestOpt]) -> (EcsDom, Entity) {
    let mut dom = EcsDom::new();
    let sel = dom.create_element_ownerless_fixture("select", sel_attrs);
    for o in opts {
        let mut attrs = Attributes::default();
        if o.selected {
            attrs.set("selected", "");
        }
        if o.disabled {
            attrs.set("disabled", "");
        }
        if let Some(v) = o.value_attr {
            attrs.set("value", v);
        }
        let opt = dom.create_element_ownerless_fixture("option", attrs);
        assert!(dom.append_child(sel, opt));
        if let Some(t) = o.text {
            let tn = dom.create_text_ownerless_fixture(t);
            assert!(dom.append_child(opt, tn));
        }
    }
    (dom, sel)
}

// -- select_selected_index tests (D-3 hoist target) ------------

#[test]
fn selected_index_explicit_selection_wins() {
    let (dom, sel) = build_select(
        Attributes::default(),
        &[TestOpt::marked(false, false), TestOpt::marked(true, false)],
    );
    assert_eq!(select_selected_index(&dom, sel), 1.0);
}

#[test]
fn selected_index_implicit_default_first_non_disabled() {
    let (dom, sel) = build_select(
        Attributes::default(),
        &[
            TestOpt::marked(false, true),
            TestOpt::marked(false, true),
            TestOpt::marked(false, false),
        ],
    );
    assert_eq!(select_selected_index(&dom, sel), 2.0);
}

#[test]
fn selected_index_returns_neg1_when_all_disabled_and_none_selected() {
    let (dom, sel) = build_select(
        Attributes::default(),
        &[TestOpt::marked(false, true), TestOpt::marked(false, true)],
    );
    assert_eq!(select_selected_index(&dom, sel), -1.0);
}

#[test]
fn selected_index_returns_neg1_for_listbox_with_no_selection() {
    let mut attrs = Attributes::default();
    attrs.set("size", "5");
    let (dom, sel) = build_select(attrs, &[TestOpt::default(), TestOpt::default()]);
    assert_eq!(select_selected_index(&dom, sel), -1.0);
}

#[test]
fn selected_index_returns_neg1_for_multiple_with_no_selection() {
    let mut attrs = Attributes::default();
    attrs.set("multiple", "");
    let (dom, sel) = build_select(attrs, &[TestOpt::default(), TestOpt::default()]);
    assert_eq!(select_selected_index(&dom, sel), -1.0);
}

#[test]
fn selected_index_explicit_overrides_disabled_and_listbox() {
    // Even on a listbox `<select size=5>`, an explicit `selected`
    // attr wins.
    let mut attrs = Attributes::default();
    attrs.set("size", "5");
    let (dom, sel) = build_select(
        attrs,
        &[
            TestOpt::default(),
            TestOpt::marked(true, false),
            TestOpt::default(),
        ],
    );
    assert_eq!(select_selected_index(&dom, sel), 1.0);
}

#[test]
fn selected_index_first_explicit_wins_over_later_explicit() {
    let (dom, sel) = build_select(
        Attributes::default(),
        &[TestOpt::marked(true, false), TestOpt::marked(true, false)],
    );
    assert_eq!(select_selected_index(&dom, sel), 0.0);
}

// -- option_value_string / select_get_value tests (D-4 hoist) --

#[test]
fn option_value_string_uses_value_attr_when_present() {
    let (dom, sel) = build_select(
        Attributes::default(),
        &[TestOpt {
            value_attr: Some("blue"),
            text: Some("Blue"),
            ..Default::default()
        }],
    );
    let opt = dom.children(sel)[0];
    assert_eq!(option_value_string(&dom, opt), "blue");
}

#[test]
fn option_value_string_falls_back_to_text_content() {
    let (dom, sel) = build_select(
        Attributes::default(),
        &[TestOpt {
            text: Some("Red"),
            ..Default::default()
        }],
    );
    let opt = dom.children(sel)[0];
    assert_eq!(option_value_string(&dom, opt), "Red");
}

#[test]
fn option_value_string_empty_when_neither_present() {
    let (dom, sel) = build_select(Attributes::default(), &[TestOpt::default()]);
    let opt = dom.children(sel)[0];
    assert_eq!(option_value_string(&dom, opt), "");
}

#[test]
fn select_get_value_returns_first_selected_option_value() {
    let (mut dom, sel) = build_select(
        Attributes::default(),
        &[
            TestOpt::valued("a"),
            TestOpt::valued("b"),
            TestOpt::valued("c"),
        ],
    );
    let opts: Vec<Entity> = dom.children(sel);
    dom.set_attribute(opts[1], "selected", "");
    assert_eq!(select_get_value(&dom, sel), "b");
}

#[test]
fn select_get_value_implicit_default_first_non_disabled() {
    let (mut dom, sel) = build_select(
        Attributes::default(),
        &[
            TestOpt::valued("a"),
            TestOpt::valued("b"),
            TestOpt::valued("c"),
        ],
    );
    let opts: Vec<Entity> = dom.children(sel);
    dom.set_attribute(opts[0], "disabled", "");
    assert_eq!(select_get_value(&dom, sel), "b");
}

#[test]
fn select_get_value_returns_empty_string_when_listbox_with_no_selection() {
    // Size 5 avoids automatic selection of the first enabled option
    // (HTML §4.10.7, selectedness setting algorithm step 6). This checks
    // the empty getter result only. With no selection, §4.10.22.4 step 5.6
    // requires zero entries (#11-select-single-entry-list).
    let mut attrs = Attributes::default();
    attrs.set("size", "5");
    let (dom, sel) = build_select(attrs, &[TestOpt::valued("a")]);
    assert_eq!(select_get_value(&dom, sel), "");
}

// -- select_set_value tests (D-4 hoist) ------------------------

#[test]
fn select_set_value_marks_first_matching_option() {
    let (mut dom, sel) = build_select(
        Attributes::default(),
        &[
            TestOpt::valued("a"),
            TestOpt::valued("b"),
            TestOpt::valued("c"),
        ],
    );
    select_set_value(&mut dom, sel, &"b".into());
    assert_eq!(select_selected_index(&dom, sel), 1.0);
    assert_eq!(select_get_value(&dom, sel), "b");
}

#[test]
fn select_set_value_clears_other_selections() {
    let (mut dom, sel) = build_select(
        Attributes::default(),
        &[TestOpt::valued("a"), TestOpt::valued("b")],
    );
    let opts: Vec<Entity> = dom.children(sel);
    dom.set_attribute(opts[0], "selected", "");
    select_set_value(&mut dom, sel, &"b".into());
    // First option's `selected` attribute was cleared.
    assert!(!dom
        .world()
        .get::<&Attributes>(opts[0])
        .unwrap()
        .contains("selected"));
    assert!(dom
        .world()
        .get::<&Attributes>(opts[1])
        .unwrap()
        .contains("selected"));
}

#[test]
fn select_set_value_no_match_leaves_no_selection() {
    let (mut dom, sel) = build_select(
        Attributes::default(),
        &[TestOpt::valued("a"), TestOpt::valued("b")],
    );
    let opts: Vec<Entity> = dom.children(sel);
    dom.set_attribute(opts[0], "selected", "");
    select_set_value(&mut dom, sel, &"missing".into());
    // All options' `selected` attribute is cleared.
    assert!(!dom
        .world()
        .get::<&Attributes>(opts[0])
        .unwrap()
        .contains("selected"));
}

#[test]
fn select_set_value_first_match_wins() {
    let (mut dom, sel) = build_select(
        Attributes::default(),
        &[
            TestOpt::valued("dup"),
            TestOpt::valued("dup"),
            TestOpt::valued("other"),
        ],
    );
    select_set_value(&mut dom, sel, &"dup".into());
    assert_eq!(select_selected_index(&dom, sel), 0.0);
}

// -- select_set_selected_index tests (D-4 hoist) ---------------

#[test]
fn select_set_selected_index_in_range() {
    let (mut dom, sel) = build_select(
        Attributes::default(),
        &[TestOpt::valued("a"), TestOpt::valued("b")],
    );
    select_set_selected_index(&mut dom, sel, 1);
    assert_eq!(select_selected_index(&dom, sel), 1.0);
}

#[test]
fn select_set_selected_index_clears_existing_then_sets() {
    let (mut dom, sel) = build_select(
        Attributes::default(),
        &[TestOpt::valued("a"), TestOpt::valued("b")],
    );
    let opts: Vec<Entity> = dom.children(sel);
    dom.set_attribute(opts[0], "selected", "");
    select_set_selected_index(&mut dom, sel, 1);
    assert!(!dom
        .world()
        .get::<&Attributes>(opts[0])
        .unwrap()
        .contains("selected"));
    assert!(dom
        .world()
        .get::<&Attributes>(opts[1])
        .unwrap()
        .contains("selected"));
}

#[test]
fn select_set_selected_index_negative_clears_all() {
    let (mut dom, sel) = build_select(
        Attributes::default(),
        &[TestOpt::valued("a"), TestOpt::valued("b")],
    );
    let opts: Vec<Entity> = dom.children(sel);
    dom.set_attribute(opts[0], "selected", "");
    select_set_selected_index(&mut dom, sel, -1);
    for opt in &opts {
        assert!(!dom
            .world()
            .get::<&Attributes>(*opt)
            .unwrap()
            .contains("selected"));
    }
}

#[test]
fn select_set_selected_index_out_of_range_clears_all() {
    let (mut dom, sel) = build_select(
        Attributes::default(),
        &[TestOpt::valued("a"), TestOpt::valued("b")],
    );
    let opts: Vec<Entity> = dom.children(sel);
    dom.set_attribute(opts[0], "selected", "");
    select_set_selected_index(&mut dom, sel, 99);
    for opt in &opts {
        assert!(!dom
            .world()
            .get::<&Attributes>(*opt)
            .unwrap()
            .contains("selected"));
    }
}
