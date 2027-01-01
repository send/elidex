use super::*;
use crate::{option_text, with_option_label, FormControlKind};
use elidex_ecs::{Attributes, Namespace, NewNodeOwner};
use elidex_form_core::{set_select_value, set_selected_index, settle_created_selects};

fn attributes(pairs: &[(&str, &str)]) -> Attributes {
    let mut attrs = Attributes::default();
    for &(name, value) in pairs {
        attrs.set(name, value);
    }
    attrs
}

/// A select with an option for each text, made as a parser makes it.
fn make_select(
    attrs: &[(&str, &str)],
    options: &[(&[(&str, &str)], &str)],
) -> (EcsDom, Entity, Vec<Entity>) {
    let mut dom = EcsDom::new();
    let select = dom.create_element_ownerless_fixture("select", attributes(attrs));
    let nodes = options
        .iter()
        .map(|&(attrs, text)| {
            let option = dom.create_element_ownerless_fixture("option", attributes(attrs));
            let text = dom.create_text_ownerless_fixture(text);
            assert!(dom.append_child(option, text) && dom.append_child(select, option));
            option
        })
        .collect();
    settle_created_selects(&mut dom, select);
    (dom, select, nodes)
}

fn label(dom: &EcsDom, option: Entity) -> String {
    with_option_label(dom, option, str::to_owned)
}

const COLORS: &[(&[(&str, &str)], &str)] = &[
    (&[("value", "r")], "Red"),
    (&[("value", "g")], "Green"),
    (&[("value", "b")], "Blue"),
];

#[test]
fn option_generated_text_and_display_label_are_separate_from_value() {
    let (mut dom, select, options) = make_select(&[], &[(&[("label", "Display")], "Red")]);
    let option = options[0];
    let doc = dom.create_document_root();
    assert!(dom.append_child(doc, select));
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
    assert_eq!(label(&dom, option), "Display");
    assert_eq!(select_get_value(&dom, select), "Red");
}

#[test]
fn display_fallback_includes_image_alt_only_for_rendering() {
    let (mut dom, select, options) = make_select(&[], &[(&[], "Red")]);
    let option = options[0];
    let img = dom.create_element_ownerless_fixture("img", attributes(&[("alt", " image ")]));
    assert!(dom.append_child(option, img));
    refresh_option_label(&mut dom, option);
    // The display label includes the image alternative (§15.5.16).
    // HTML §4.10.10 uses includeAltText = false for text and fallback value.
    assert_eq!(label(&dom, option), "Red image");
    assert_eq!(option_text(&dom, option), "Red");
    assert_eq!(select_get_value(&dom, select), "Red");
}

#[test]
fn a_label_is_read_before_anything_wrote_it() {
    let mut dom = EcsDom::new();
    let option =
        dom.create_element_ownerless_fixture("option", attributes(&[("label", "Display")]));
    assert_eq!(label(&dom, option), "Display");
}

#[test]
fn text_between_the_options_is_no_option() {
    let (mut dom, select, options) = make_select(&[], COLORS);
    let space = dom.create_text_ownerless_fixture("\n  ");
    assert!(dom.insert_before(select, space, options[0]));
    assert_eq!(select_selected_index(&dom, select), 0);
    assert_eq!(find_option_index_in_tree(&dom, options[2]), Some(2));
}

#[test]
fn navigate_select_steps_over_disabled_options_and_stops_at_the_ends() {
    let (mut dom, select, _) = make_select(
        &[],
        &[
            (&[("disabled", "")], "A"),
            (&[], "B"),
            (&[("disabled", "")], "C"),
            (&[], "D"),
            (&[("disabled", "")], "E"),
        ],
    );
    let mut step = |forward| {
        let changed = navigate_select(&mut dom, select, forward);
        (changed, select_selected_index(&dom, select))
    };
    assert_eq!(step(false), (false, 1));
    assert_eq!(step(true), (true, 3));
    assert_eq!(step(true), (false, 3));
    assert_eq!(step(false), (true, 1));
}

#[test]
fn navigate_select_without_a_selected_option() {
    let (mut dom, select, _) = make_select(&[], COLORS);
    set_selected_index(&mut dom, select, -1);
    assert!(!navigate_select(&mut dom, select, false));
    assert!(navigate_select(&mut dom, select, true));
    assert_eq!(select_selected_index(&dom, select), 0);
}

#[test]
fn navigate_select_leaves_a_disabled_or_multiple_or_empty_select_alone() {
    for name in ["disabled", "multiple"] {
        let (mut dom, select, _) = make_select(&[(name, "")], COLORS);
        let before = select_selected_index(&dom, select);
        assert!(!navigate_select(&mut dom, select, true), "{name}");
        assert_eq!(select_selected_index(&dom, select), before, "{name}");
    }
    let (mut dom, select, _) = make_select(&[], COLORS);
    let fieldset =
        dom.create_element_ownerless_fixture("fieldset", attributes(&[("disabled", "")]));
    assert!(dom.append_child(fieldset, select));
    assert!(!navigate_select(&mut dom, select, true));
    let (mut dom, select, _) = make_select(&[], &[]);
    assert!(!navigate_select(&mut dom, select, true));
}

#[test]
fn the_getters_give_the_first_selected_option_or_nothing() {
    type Case<'a> = (
        &'a [(&'a str, &'a str)],
        &'a [(&'a [(&'a str, &'a str)], &'a str)],
        i32,
        &'a str,
    );
    const ON: (&str, &str) = ("selected", "");
    const OFF: (&str, &str) = ("disabled", "");
    let cases: [Case<'_>; 8] = [
        (&[], &[], -1, ""),
        (&[], &[(&[], "a"), (&[ON], "b")], 1, "b"),
        (&[], &[(&[OFF], "a"), (&[], "b")], 1, "b"),
        (&[], &[(&[OFF], "a"), (&[OFF], "b")], -1, ""),
        (&[], &[(&[ON], "a"), (&[ON], "b")], 1, "b"),
        (&[("size", "5")], &[(&[], "a"), (&[ON], "b")], 1, "b"),
        (&[("size", "5")], &[(&[], "a")], -1, ""),
        (
            &[("multiple", "")],
            &[(&[], "a"), (&[ON], "b"), (&[ON], "c")],
            1,
            "b",
        ),
    ];
    for (attrs, options, index, value) in cases {
        let (dom, select, _) = make_select(attrs, options);
        assert_eq!(select_selected_index(&dom, select), index, "{options:?}");
        assert_eq!(select_get_value(&dom, select), value, "{options:?}");
    }
}

/// A size of 0 is a display size of 0, which has no default option, and the select
/// is not a list box either (HTML §4.10.7, §15.5.16).
#[test]
fn a_size_of_zero_selects_no_option_by_default() {
    let (mut dom, select, _) = make_select(&[("size", "0")], COLORS);
    assert_eq!(select_selected_index(&dom, select), -1);
    assert_eq!(select_get_value(&dom, select), "");
    assert!(crate::create_form_control_state(&mut dom, select));
    let kind = dom.world().get::<&FormControlState>(select).unwrap().kind;
    assert_eq!(kind, FormControlKind::Select);
    assert!(is_drop_down_select(&dom, select));
}

#[test]
fn the_value_of_an_option_is_its_attribute_or_its_text() {
    let (dom, _, options) = make_select(
        &[],
        &[(&[("value", "blue")], "Blue"), (&[], "Red"), (&[], "")],
    );
    let values: Vec<_> = options
        .iter()
        .map(|&option| option_value_string(&dom, option))
        .collect();
    assert_eq!(values, ["blue", "Red", ""].map(DomString::from));
}

#[test]
fn the_setters_choose_one_option_or_none_and_write_no_attribute() {
    type Set = fn(&mut EcsDom, Entity);
    let cases: [(Set, i32); 6] = [
        (|dom, select| set_select_value(dom, select, &"b".into()), 2),
        (
            |dom, select| set_select_value(dom, select, &"missing".into()),
            -1,
        ),
        (|dom, select| set_selected_index(dom, select, 0), 0),
        (|dom, select| set_selected_index(dom, select, 1), 1),
        (|dom, select| set_selected_index(dom, select, -1), -1),
        (|dom, select| set_selected_index(dom, select, 99), -1),
    ];
    for attrs in [&[][..], &[("multiple", "")][..]] {
        for (case, (set, expected)) in cases.into_iter().enumerate() {
            let (mut dom, select, options) = make_select(attrs, COLORS);
            dom.set_attribute(options[1], "selected", "");
            settle_created_selects(&mut dom, select);
            set(&mut dom, select);
            let selected: Vec<i32> = (0..3)
                .filter(|&i| crate::is_selected(&dom, options[usize::try_from(i).unwrap()]))
                .collect();
            let wanted: Vec<i32> = (expected >= 0).then_some(expected).into_iter().collect();
            assert_eq!(selected, wanted, "{case} {attrs:?}");
            assert_eq!(select_selected_index(&dom, select), expected, "{case}");
            assert!(dom.has_attribute(options[1], "selected"), "{case}");
            assert!(!dom.has_attribute(options[0], "selected"), "{case}");
        }
    }
}

#[test]
fn the_first_option_with_the_value_is_chosen() {
    let same: &[(&str, &str)] = &[("value", "same")];
    let (mut dom, select, _) = make_select(&[], &[(&[], "a"), (same, "b"), (same, "c")]);
    set_select_value(&mut dom, select, &"same".into());
    assert_eq!(select_selected_index(&dom, select), 1);
}

// -- find_option_select ------------------------------------------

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

/// The options of a select are those of HTML. An element of another namespace between
/// them and the select is no group.
#[test]
fn foreign_options_are_no_choices_and_foreign_groups_no_groups() {
    for foreign in [None, Some("option"), Some("optgroup")] {
        let mut dom = EcsDom::new();
        let [select, group, grouped, option] = ["select", "optgroup", "option", "option"]
            .map(|tag| dom.create_element_ownerless_fixture(tag, Attributes::default()));
        assert!(dom.append_child(select, group) && dom.append_child(group, grouped));
        assert!(dom.append_child(select, option));
        assert!(dom.set_attribute(group, "disabled", "").did_set);
        let (element, expected) = match foreign {
            None => (None, vec![(grouped, true), (option, false)]),
            Some("option") => (Some(grouped), vec![(option, false)]),
            Some(_) => (Some(group), vec![(grouped, false), (option, false)]),
        };
        if let Some(element) = element {
            dom.world_mut().insert_one(element, Namespace::Svg).unwrap();
        }
        let found: Vec<_> = options_of(&dom, select)
            .map(|step| (step.node, step.is_disabled(&dom)))
            .collect();
        assert_eq!(found, expected, "{foreign:?}");
    }
}

#[test]
fn a_drop_down_box_has_no_multiple_and_a_small_display_size() {
    for (attrs, expected) in [
        (&[][..], true),
        (&[("size", "0")][..], true),
        (&[("size", "1")][..], true),
        (&[("size", "2")][..], false),
        (&[("multiple", "")][..], false),
        (&[("multiple", ""), ("size", "1")][..], false),
    ] {
        let mut dom = EcsDom::new();
        let select = dom.create_element_ownerless_fixture("select", Attributes::default());
        for &(name, value) in attrs {
            dom.set_attribute(select, name, value);
        }
        assert!(crate::create_form_control_state(&mut dom, select));
        assert_eq!(is_drop_down_select(&dom, select), expected, "{attrs:?}");
    }
}

#[test]
fn a_position_above_the_range_of_long_gives_its_greatest_value() {
    assert_eq!(idl_index(7), 7);
    assert_eq!(idl_index(usize::MAX), i32::MAX);
}
