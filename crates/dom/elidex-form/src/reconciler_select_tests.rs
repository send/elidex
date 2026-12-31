//! What gives a select another selected option, and what does not (HTML §4.10.7,
//! §4.10.9, §4.10.10).

use super::*;
use elidex_form_core::{reset_select, selected_option, set_option_selected, set_selected_index};

/// A document whose `<body>` holds the select, with the reconciler installed.
struct Page {
    dom: EcsDom,
    body: Entity,
    select: Entity,
}

impl Page {
    fn new(attributes: &[&str]) -> Self {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        assert!(dom
            .set_mutation_dispatcher(Box::new(FormControlOnlyTestDispatcher(
                FormControlReconciler
            )))
            .is_none());
        let body = node(&mut dom, "body", &[]);
        let select = node(&mut dom, "select", attributes);
        assert!(dom.append_child(document, body) && dom.append_child(body, select));
        Self { dom, body, select }
    }

    fn option(&mut self, attributes: &[&str]) -> Entity {
        let option = node(&mut self.dom, "option", attributes);
        assert!(self.dom.append_child(self.select, option));
        option
    }

    /// A copy of the select, as `cloneNode(true)` makes it.
    fn copy(&mut self) -> Entity {
        let owner = elidex_ecs::NewNodeOwner::ownerless_fixture();
        let copy = self
            .dom
            .clone_subtree(self.select, &mut Vec::new(), owner)
            .unwrap();
        let cause = CreationCause::Clone(elidex_ecs::CloneScope::Subtree);
        self.dom.fire_subtree_created(copy, cause);
        copy
    }

    fn selected(&self) -> Option<Entity> {
        selected_option(&self.dom, self.select)
    }

    fn all_selected(&self) -> Vec<Entity> {
        elidex_form_core::options_of(&self.dom, self.select)
            .map(|step| step.node)
            .filter(|&option| crate::is_selected(&self.dom, option))
            .collect()
    }
}

/// An element with the attributes `names`, each with an empty value.
fn node(dom: &mut EcsDom, tag: &str, names: &[&str]) -> Entity {
    let mut attrs = Attributes::default();
    for name in names {
        attrs.set(*name, "");
    }
    dom.create_element_ownerless_fixture(tag, attrs)
}

#[test]
fn an_inserted_option_is_selected_if_it_is_the_first_or_a_selected_one() {
    let mut page = Page::new(&[]);
    let disabled = page.option(&["disabled"]);
    assert_eq!(page.selected(), None);
    let first = page.option(&[]);
    assert_eq!(page.selected(), Some(first));
    page.option(&[]);
    assert_eq!(page.selected(), Some(first));
    // The option that is inserted wins, also before the selected one.
    let marked = node(&mut page.dom, "option", &["selected"]);
    assert!(page.dom.insert_before(page.select, marked, disabled));
    assert_eq!(page.all_selected(), [marked]);
}

#[test]
fn options_come_in_with_a_group_a_wrapper_or_a_fragment() {
    for wrapper in ["optgroup", "div"] {
        let mut page = Page::new(&[]);
        page.option(&[]);
        let holder = node(&mut page.dom, wrapper, &[]);
        let options = [(); 2].map(|()| node(&mut page.dom, "option", &["selected"]));
        assert!(page.dom.insert_children_before(holder, &options, None));
        assert!(page.dom.append_child(page.select, holder));
        assert_eq!(page.all_selected(), [options[1]], "{wrapper}");
        assert!(page.dom.remove_child(page.select, holder));
        assert_eq!(page.all_selected().len(), 1, "{wrapper}");
        assert!(!page.all_selected().contains(&options[1]), "{wrapper}");
    }
    let mut page = Page::new(&[]);
    let options = [(); 2].map(|()| node(&mut page.dom, "option", &["selected"]));
    assert!(page.dom.insert_children_before(page.select, &options, None));
    assert_eq!(page.all_selected(), [options[1]]);
}

#[test]
fn a_select_with_multiple_keeps_every_selected_option() {
    let mut page = Page::new(&["multiple"]);
    let [first, second] = [(); 2].map(|()| page.option(&["selected"]));
    page.option(&[]);
    assert_eq!(page.all_selected(), [first, second]);
    // Without `multiple` the first one stays.
    page.dom.remove_attribute(page.select, "multiple");
    assert_eq!(page.all_selected(), [first]);
    page.dom.set_attribute(page.select, "multiple", "");
    assert_eq!(page.all_selected(), [first]);
}

#[test]
fn removing_the_selected_option_selects_the_first_enabled_one() {
    let mut page = Page::new(&[]);
    page.option(&["disabled"]);
    let enabled = page.option(&[]);
    let marked = page.option(&["selected"]);
    assert!(page.dom.remove_child(page.select, marked));
    assert_eq!(page.all_selected(), [enabled]);
    assert!(crate::is_selected(&page.dom, marked));
    // The select of an option that left is no longer its select.
    set_option_selected(&mut page.dom, marked, true);
    assert_eq!(page.all_selected(), [enabled]);
}

#[test]
fn a_moved_option_leaves_one_select_and_joins_the_other() {
    let mut page = Page::new(&[]);
    let [stays, moves] = [&[][..], &["selected"]].map(|names| page.option(names));
    let other = node(&mut page.dom, "select", &[]);
    let there = node(&mut page.dom, "option", &[]);
    assert!(page.dom.append_child(other, there) && page.dom.append_child(page.body, other));
    assert_eq!(selected_option(&page.dom, other), Some(there));
    assert!(page.dom.append_child(other, moves));
    assert_eq!(page.all_selected(), [stays]);
    assert_eq!(selected_option(&page.dom, other), Some(moves));
    assert!(!crate::is_selected(&page.dom, there));
}

#[test]
fn an_option_that_is_inserted_again_is_removed_first() {
    let mut page = Page::new(&[]);
    let [first, second] = [(); 2].map(|()| page.option(&[]));
    assert!(page.dom.append_child(page.select, first));
    // While `first` was away `second` was selected; `first` came back selected.
    assert_eq!(page.all_selected(), [first]);
    assert!(page.dom.append_child(page.select, second));
    assert_eq!(page.all_selected(), [first]);
}

#[test]
fn only_a_change_of_the_options_settles_a_select_without_a_selection() {
    let mut page = Page::new(&[]);
    let [first, second] = [(); 2].map(|()| page.option(&[]));
    set_selected_index(&mut page.dom, page.select, -1);
    let text = page.dom.create_text_ownerless_fixture("x");
    let markup = node(&mut page.dom, "span", &[]);
    assert!(page.dom.append_child(first, text) && page.dom.append_child(page.select, markup));
    assert!(page.dom.remove_child(page.select, markup));
    assert!(page.dom.remove_child(page.body, page.select));
    assert!(page.dom.append_child(page.body, page.select));
    let (select, body) = (page.select, page.body);
    let section = node(&mut page.dom, "div", &[]);
    assert!(page.dom.append_child(body, section) && page.dom.append_child(section, select));
    assert_eq!(page.selected(), None);
    assert!(page.dom.remove_child(select, second));
    assert_eq!(page.selected(), Some(first));
}

/// Each change of an attribute after `selectedIndex = -1`, and whether it settles.
#[test]
fn attributes_that_settle_a_select() {
    type Write = fn(&mut EcsDom, Entity, Entity, Entity);
    let cases: [(&str, bool, Write); 10] = [
        ("size, the same value", true, |dom, select, _, _| {
            dom.set_attribute(select, "size", "1");
        }),
        ("size, removed", true, |dom, select, _, _| {
            dom.remove_attribute(select, "size");
        }),
        ("size, a list box", false, |dom, select, _, _| {
            dom.set_attribute(select, "size", "3");
        }),
        ("size, zero", false, |dom, select, _, _| {
            dom.set_attribute(select, "size", "0");
        }),
        ("multiple", false, |dom, select, _, _| {
            dom.set_attribute(select, "multiple", "");
        }),
        ("option disabled", true, |dom, _, _, option| {
            dom.set_attribute(option, "disabled", "");
        }),
        ("option selected, dirty", true, |dom, _, _, option| {
            dom.set_attribute(option, "selected", "");
        }),
        ("group disabled", true, |dom, _, group, _| {
            dom.set_attribute(group, "disabled", "");
        }),
        ("another attribute", false, |dom, select, group, option| {
            for node in [select, group, option] {
                dom.set_attribute(node, "title", "t");
            }
        }),
        ("another value", false, |dom, _, group, option| {
            // Written before the selection was cleared.
            dom.set_attribute(option, "label", "x");
            dom.set_attribute(group, "label", "x");
        }),
    ];
    for (name, settles, write) in cases {
        let mut page = Page::new(&[]);
        page.dom.set_attribute(page.select, "size", "1");
        let first = page.option(&[]);
        let group = node(&mut page.dom, "optgroup", &[]);
        let option = node(&mut page.dom, "option", &[]);
        assert!(page.dom.append_child(group, option));
        assert!(page.dom.append_child(page.select, group));
        set_selected_index(&mut page.dom, page.select, 1);
        set_selected_index(&mut page.dom, page.select, -1);
        write(&mut page.dom, page.select, group, option);
        assert_eq!(page.selected(), settles.then_some(first), "{name}");
    }
}

/// Only a display size of 1 selects an option by default. Another one leaves the
/// selection as it is.
#[test]
fn another_display_size_leaves_the_selected_option() {
    for size in ["0", "2"] {
        let mut page = Page::new(&[]);
        let option = page.option(&[]);
        page.dom.set_attribute(page.select, "size", size);
        assert_eq!(page.selected(), Some(option), "{size}");
        assert!(page.dom.remove_child(page.select, option));
        page.option(&[]);
        assert_eq!(page.selected(), None, "{size}, a new option");
    }
}

#[test]
fn another_value_of_a_present_attribute_settles_nothing() {
    for (tag, name) in [
        ("option", "disabled"),
        ("optgroup", "disabled"),
        ("select", "multiple"),
    ] {
        let mut page = Page::new(&[]);
        let group = node(&mut page.dom, "optgroup", &[]);
        assert!(page.dom.append_child(page.select, group));
        page.option(&[]);
        let option = page.option(&[]);
        let target = match tag {
            "option" => option,
            "optgroup" => group,
            _ => page.select,
        };
        page.dom.set_attribute(target, name, "");
        set_selected_index(&mut page.dom, page.select, -1);
        page.dom.set_attribute(target, name, "x");
        assert_eq!(page.selected(), None, "{tag} {name}");
    }
}

#[test]
fn the_selected_attribute_is_followed_until_the_option_is_dirty() {
    let mut page = Page::new(&[]);
    let [first, second, third] = [(); 3].map(|()| page.option(&[]));
    page.dom.set_attribute(second, "selected", "");
    assert_eq!(page.all_selected(), [second]);
    page.dom.set_attribute(first, "selected", "");
    assert_eq!(page.all_selected(), [first]);
    page.dom.remove_attribute(first, "selected");
    // The first enabled option is selected without a selected one.
    assert_eq!(page.all_selected(), [first]);
    set_option_selected(&mut page.dom, third, true);
    page.dom.set_attribute(third, "selected", "");
    page.dom.remove_attribute(third, "selected");
    assert_eq!(page.all_selected(), [third]);
    reset_select(&mut page.dom, page.select);
    assert_eq!(page.all_selected(), [second]);
    page.dom.set_attribute(third, "selected", "");
    assert_eq!(page.all_selected(), [third]);
}

#[test]
fn a_disabled_attribute_moves_only_the_default_selection() {
    let mut page = Page::new(&["size"]);
    let [first, second] = [(); 2].map(|()| page.option(&[]));
    assert_eq!(page.all_selected(), [first]);
    page.dom.set_attribute(first, "disabled", "");
    // A selected option stays selected when it is disabled.
    assert_eq!(page.all_selected(), [first]);
    assert!(page.dom.remove_child(page.select, first));
    assert!(page.dom.insert_before(page.select, first, second));
    assert_eq!(page.all_selected(), [first]);
}

/// A subtree that is cloned or imported starts from the attributes, in tree order.
#[test]
fn a_cloned_select_starts_from_the_attributes() {
    let mut page = Page::new(&[]);
    let group = node(&mut page.dom, "optgroup", &[]);
    let grouped = node(&mut page.dom, "option", &[]);
    assert!(page.dom.append_child(group, grouped) && page.dom.append_child(page.select, group));
    let last = page.option(&[]);
    set_selected_index(&mut page.dom, page.select, 1);
    assert_eq!(page.selected(), Some(last));
    let index = |dom: &EcsDom, select| crate::select_selected_index(dom, select);
    let copy = page.copy();
    assert_eq!(index(&page.dom, copy), 0);
    page.dom.set_attribute(last, "selected", "");
    let copy = page.copy();
    assert_eq!(index(&page.dom, copy), 1);
    // Inserting the select, or an ancestor, keeps the selection of a script.
    set_selected_index(&mut page.dom, copy, -1);
    assert!(page.dom.append_child(page.body, copy));
    assert_eq!(index(&page.dom, copy), -1);
}

#[test]
fn an_option_of_a_select_that_is_gone() {
    let mut page = Page::new(&[]);
    let option = page.option(&[]);
    assert!(page.dom.remove_child(page.select, option));
    assert!(page.dom.despawn_subtree(page.select));
    set_option_selected(&mut page.dom, option, false);
    page.dom.set_attribute(option, "disabled", "");
    assert!(!crate::is_selected(&page.dom, option));
}
