use super::*;
use elidex_ecs::Attributes;

const SELECTED: (&str, &str) = ("selected", "");
const DISABLED: (&str, &str) = ("disabled", "");

fn element(dom: &mut EcsDom, tag: &str, attributes: &[(&str, &str)]) -> Entity {
    let mut attrs = Attributes::default();
    for &(name, value) in attributes {
        attrs.set(name, value);
    }
    dom.create_element_ownerless_fixture(tag, attrs)
}

/// A select in a document, made with its options as a parser makes them.
fn select(
    attributes: &[(&str, &str)],
    options: &[&[(&str, &str)]],
) -> (EcsDom, Entity, Vec<Entity>) {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let owner = dom.node_document_for_new_nodes(document);
    let mut attrs = Attributes::default();
    for &(name, value) in attributes {
        attrs.set(name, value);
    }
    let select = dom.create_element_with_owner("select", attrs, owner);
    let options: Vec<_> = options
        .iter()
        .map(|attributes| {
            let option = element(&mut dom, "option", attributes);
            assert!(dom.append_child(select, option));
            option
        })
        .collect();
    settle_created_selects(&mut dom, select);
    (dom, select, options)
}

fn selected(dom: &EcsDom, options: &[Entity]) -> Vec<usize> {
    (0..options.len())
        .filter(|&i| is_selected(dom, options[i]))
        .collect()
}

#[test]
fn a_made_select_has_the_last_selected_or_the_first_enabled_option() {
    type Case<'a> = (
        &'a [(&'a str, &'a str)],
        &'a [&'a [(&'a str, &'a str)]],
        &'a [usize],
    );
    let cases: [Case<'_>; 8] = [
        (&[], &[&[], &[]], &[0]),
        (&[], &[&[DISABLED], &[]], &[1]),
        (&[], &[&[DISABLED], &[DISABLED]], &[]),
        (&[], &[&[SELECTED], &[SELECTED], &[]], &[1]),
        (&[], &[&[], &[SELECTED, DISABLED]], &[1]),
        (&[("size", "2")], &[&[], &[]], &[]),
        (&[("size", "0")], &[&[], &[]], &[]),
        (
            &[("multiple", "")],
            &[&[SELECTED], &[SELECTED], &[]],
            &[0, 1],
        ),
    ];
    for (attributes, options, expected) in cases {
        let (dom, _, nodes) = select(attributes, options);
        assert_eq!(
            selected(&dom, &nodes),
            expected,
            "{attributes:?} {options:?}"
        );
    }
}

#[test]
fn a_write_moves_the_version_once_and_only_for_another_selection() {
    let (mut dom, select, options) = select(&[], &[&[], &[], &[]]);
    let document = dom.document_root().unwrap();
    let moved = |dom: &mut EcsDom, write: &dyn Fn(&mut EcsDom)| {
        let before = dom.selector_state_version(document);
        write(dom);
        dom.selector_state_version(document) - before
    };
    assert_eq!(
        moved(&mut dom, &|dom| set_selected_index(dom, select, 2)),
        1
    );
    assert_eq!(
        moved(&mut dom, &|dom| set_selected_index(dom, select, 2)),
        0
    );
    assert_eq!(selected(&dom, &options), [2]);
    assert_eq!(moved(&mut dom, &|dom| reset_select(dom, select)), 1);
    assert_eq!(moved(&mut dom, &|dom| reset_select(dom, select)), 0);
    assert_eq!(selected(&dom, &options), [0]);
    assert_eq!(
        moved(&mut dom, &|dom| set_selected_index(dom, select, -1)),
        1
    );
    assert_eq!(selected_option(&dom, select), None);
    let set = |dom: &mut EcsDom| set_option_selected(dom, options[1], true);
    assert_eq!(moved(&mut dom, &set), 1);
    assert_eq!(selected_option(&dom, select), Some(options[1]));
}

#[test]
fn an_option_that_a_script_deselects_leaves_the_first_enabled_one() {
    let (mut dom, select, options) = select(&[], &[&[DISABLED], &[], &[SELECTED]]);
    set_option_selected(&mut dom, options[2], false);
    assert_eq!(selected(&dom, &options), [1]);
    // The first enabled option is deselected and selected again: nothing changed.
    let document = dom.document_root().unwrap();
    let version = dom.selector_state_version(document);
    set_option_selected(&mut dom, options[1], false);
    assert_eq!(dom.selector_state_version(document), version);
    assert_eq!(selected_option(&dom, select), Some(options[1]));
}

#[test]
fn another_display_size_moves_the_version_with_the_default_option() {
    let (mut dom, select, options) = select(&[("size", "2")], &[&[], &[]]);
    assert_eq!(selected(&dom, &options), [0; 0]);
    let document = dom.document_root().unwrap();
    let version = dom.selector_state_version(document);
    dom.remove_attribute(select, "size");
    selectedness_attribute_changed(&mut dom, select, "size", true, false);
    assert_eq!(selected(&dom, &options), [0]);
    assert_ne!(dom.selector_state_version(document), version);
}

/// A parser can put an option into a select first and move it out of it later.
#[test]
fn a_made_option_outside_of_a_select_starts_from_its_attribute() {
    let (mut dom, select, options) = select(&[], &[&[]]);
    let body = element(&mut dom, "body", &[]);
    assert!(is_selected(&dom, options[0]));
    assert!(dom.append_child(body, options[0]));
    settle_created_selects(&mut dom, body);
    assert!(!is_selected(&dom, options[0]));
    assert_eq!(selected_option(&dom, select), None);
}

#[test]
fn entries_are_the_selected_options_that_are_not_disabled() {
    let (mut dom, select, options) = select(
        &[("multiple", "")],
        &[&[SELECTED], &[SELECTED, DISABLED], &[], &[SELECTED]],
    );
    assert_eq!(select_entries(&dom, select), [options[0], options[3]]);
    let group = element(&mut dom, "optgroup", &[DISABLED]);
    let grouped = element(&mut dom, "option", &[SELECTED]);
    assert!(dom.append_child(group, grouped) && dom.append_child(select, group));
    update_nearest_selects(&mut dom, group, select);
    assert!(is_selected(&dom, grouped));
    assert_eq!(select_entries(&dom, select), [options[0], options[3]]);
}

#[test]
fn a_display_size_of_zero_gives_no_entry_by_default() {
    let (dom, select, _) = select(&[("size", "0")], &[&[], &[]]);
    assert!(select_entries(&dom, select).is_empty());
}

#[test]
fn a_select_misses_a_value_without_a_selection_or_with_its_placeholder() {
    const EMPTY: (&str, &str) = ("value", "");
    const FULL: (&str, &str) = ("value", "a");
    type Case<'a> = (
        &'a [(&'a str, &'a str)],
        &'a [&'a [(&'a str, &'a str)]],
        bool,
    );
    let cases: [Case<'_>; 11] = [
        (&[], &[], true),
        (&[], &[&[EMPTY], &[FULL]], true),
        (&[], &[&[FULL]], false),
        (&[], &[&[FULL], &[EMPTY, SELECTED]], false),
        (&[("size", "2")], &[&[FULL]], true),
        (&[("size", "2")], &[&[EMPTY, SELECTED]], false),
        (&[("multiple", "")], &[&[EMPTY, SELECTED]], false),
        (
            &[("multiple", ""), ("size", "1")],
            &[&[EMPTY, SELECTED], &[FULL]],
            true,
        ),
        (
            &[("multiple", ""), ("size", "1")],
            &[&[EMPTY, SELECTED], &[FULL, SELECTED]],
            false,
        ),
        (&[("multiple", "")], &[&[FULL]], true),
        (&[], &[&[FULL, DISABLED]], true),
    ];
    for (attributes, options, expected) in cases {
        let (dom, select, _) = select(attributes, options);
        assert_eq!(
            select_is_missing(&dom, select),
            expected,
            "{attributes:?} {options:?}"
        );
    }
    // An option of a group is no placeholder.
    let (mut dom, select, _) = select(&[], &[]);
    let group = element(&mut dom, "optgroup", &[]);
    let option = element(&mut dom, "option", &[EMPTY]);
    assert!(dom.append_child(group, option) && dom.append_child(select, group));
    update_nearest_selects(&mut dom, group, select);
    assert!(is_selected(&dom, option));
    assert!(!select_is_missing(&dom, select));
}

#[test]
fn a_group_disables_only_the_options_that_it_holds() {
    let mut dom = EcsDom::new();
    let select = element(&mut dom, "select", &[DISABLED]);
    let group = element(&mut dom, "optgroup", &[DISABLED]);
    let wrapper = element(&mut dom, "div", &[]);
    let [grouped, after] = [0, 1].map(|_| element(&mut dom, "option", &[]));
    assert!(dom.append_child(select, group) && dom.append_child(group, wrapper));
    assert!(dom.append_child(wrapper, grouped) && dom.append_child(select, after));
    let found: Vec<_> = options_of(&dom, select)
        .map(|step| (step.node, step.is_disabled(&dom)))
        .collect();
    assert_eq!(found, [(grouped, true), (after, false)]);
}

/// The options that the writer looks at while `count` options are added one by one, and
/// while they are removed again, the first or the last one first.
fn visits(
    attributes: &[(&str, &str)],
    option: &[(&str, &str)],
    count: usize,
    prepare: fn(&mut EcsDom, Entity),
    from_the_start: bool,
) -> (usize, usize) {
    let taken = || crate::select::VISITS.with(|visits| visits.replace(0));
    let (mut dom, select, _) = select(attributes, &[]);
    let mut options: Vec<_> = (0..count)
        .map(|_| element(&mut dom, "option", option))
        .collect();
    taken();
    for &option in &options {
        assert!(dom.append_child(select, option));
        update_nearest_selects(&mut dom, option, select);
    }
    let added = taken();
    prepare(&mut dom, select);
    taken();
    if !from_the_start {
        options.reverse();
    }
    for option in options {
        assert!(dom.remove_child(select, option));
        update_nearest_selects(&mut dom, option, select);
    }
    (added, taken())
}

#[test]
fn the_writer_looks_at_few_options() {
    const N: usize = 100;
    let keep = |_: &mut EcsDom, _| {};
    let clear = |dom: &mut EcsDom, select| set_selected_index(dom, select, -1);
    let (all, all_after) = (N * (N + 1) / 2, N * (N - 1) / 2);
    // Enabled options: the first one is selected, and the hint holds from then on.
    assert_eq!(visits(&[], &[], N, keep, false), (1, 0));
    // The selected one goes each time, and the one after it is enabled.
    assert_eq!(visits(&[], &[], N, keep, true), (1, N - 1));
    // After `selectedIndex = -1` one removal selects an option again.
    assert_eq!(visits(&[], &[], N, clear, false), (1, 1));
    for attribute in [("size", "2"), ("multiple", "")] {
        assert_eq!(visits(&[attribute], &[], N, clear, false), (0, 0));
    }
    // No option can be selected, which only a walk of all of them tells.
    for from_the_start in [false, true] {
        assert_eq!(
            visits(&[], &[DISABLED], N, clear, from_the_start),
            (all, all_after)
        );
    }
}

/// The hint is for a select without `multiple`.
#[test]
fn a_select_with_multiple_has_no_hint() {
    let (mut dom, select, _) = select(&[], &[&[], &[]]);
    let hinted = |dom: &EcsDom| dom.world().get::<&SelectedOption>(select).is_ok();
    set_selected_index(&mut dom, select, 1);
    assert!(hinted(&dom));
    dom.set_attribute(select, "multiple", "");
    selectedness_attribute_changed(&mut dom, select, "multiple", false, true);
    assert!(!hinted(&dom));
    set_selected_index(&mut dom, select, 0);
    assert!(!hinted(&dom));
    dom.remove_attribute(select, "multiple");
    selectedness_attribute_changed(&mut dom, select, "multiple", true, false);
    assert!(hinted(&dom));
}
