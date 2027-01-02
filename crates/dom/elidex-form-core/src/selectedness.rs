//! The selectedness of the options of a select (HTML §4.10.7, §4.10.10): where it
//! is kept, how it is read, and every way to change it.
//!
//! A select without `multiple` has at most one selected option after each call
//! here. Each changed selectedness moves the version of its select
//! ([`selection_version`]), and a call that changes a selection moves the selector
//! state version of the document once ([`EcsDom::selector_state_changed`]).

use elidex_ecs::{EcsDom, ElementNameQuery, Entity, TemplateContentsWalk};
use elidex_plugin::DomString;

use crate::select::select_around;
use crate::{
    display_size, find_option_select, list_of_options, option_value_string, options_of, OptionLabel,
};

/// The state of an option element (HTML §4.10.10). An option without it has the
/// state of its creation, see [`option_state`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OptionState {
    selected: bool,
    dirty: bool,
    /// The *cached nearest ancestor select element*.
    select: Option<Entity>,
}

/// On a select without `multiple`: the option that was selected last. It is a hint,
/// see [`hinted_option`]. A select with `multiple` has none.
#[derive(Clone, Copy, Debug)]
struct SelectedOption(Entity);

/// On a select: how often the selectedness of one of its options changed. A missing
/// one is 0.
struct SelectionVersion(u64);

/// The number that a changed selectedness of an option of `select` moves. An option
/// that comes or goes moves the version of the subtree instead.
#[must_use]
pub fn selection_version(dom: &EcsDom, select: Entity) -> u64 {
    dom.world()
        .get::<&SelectionVersion>(select)
        .map_or(0, |version| version.0)
}

fn is_html(dom: &EcsDom, node: Entity, name: &str) -> bool {
    dom.matches_element_name(node, ElementNameQuery::Html(name))
}

fn has_multiple(dom: &EcsDom, select: Entity) -> bool {
    dom.has_attribute(select, "multiple")
}

fn option_state(dom: &EcsDom, option: Entity) -> OptionState {
    dom.world().get::<&OptionState>(option).map_or_else(
        |_| OptionState {
            selected: dom.has_attribute(option, "selected"),
            dirty: false,
            select: None,
        },
        |state| *state,
    )
}

/// Whether `node` is an HTML option element whose selectedness is true.
#[must_use]
pub fn is_selected(dom: &EcsDom, node: Entity) -> bool {
    is_html(dom, node, "option") && option_state(dom, node).selected
}

/// The first selected option in the list of options of `select`.
#[must_use]
pub fn selected_option(dom: &EcsDom, select: Entity) -> Option<Entity> {
    if !has_multiple(dom, select) {
        if let Some(option) = hinted_option(dom, select) {
            return Some(option);
        }
    }
    options_of(dom, select)
        .map(|step| step.node)
        .find(|&option| is_selected(dom, option))
}

/// The option that [`SelectedOption`] names, if it is still a selected option of
/// `select`. While it is one, it is the only one of a select without `multiple`.
fn hinted_option(dom: &EcsDom, select: Entity) -> Option<Entity> {
    let option = dom.world().get::<&SelectedOption>(select).ok()?.0;
    dom.world()
        .get::<&OptionState>(option)
        .is_ok_and(|state| state.selected && state.select == Some(select))
        .then_some(option)
}

/// `option` with this state is in the list of `state.select` or in none now: it gets or
/// loses its [`OptionLabel`].
fn put_state(dom: &mut EcsDom, option: Entity, state: OptionState) {
    if state.select.is_some() {
        let label = OptionLabel::of(dom, option);
        let _ = dom.world_mut().insert(option, (state, label));
    } else {
        let _ = dom.world_mut().insert_one(option, state);
        let _ = dom.world_mut().remove_one::<OptionLabel>(option);
    }
}

fn remember(dom: &mut EcsDom, select: Entity, option: Entity) {
    let _ = dom.world_mut().insert_one(select, SelectedOption(option));
}

/// Set the selectedness, and with `Some` the dirtiness. Whether the selectedness
/// is another one now.
fn assign(dom: &mut EcsDom, option: Entity, selected: bool, dirty: Option<bool>) -> bool {
    let old = option_state(dom, option);
    let new = OptionState {
        selected,
        dirty: dirty.unwrap_or(old.dirty),
        ..old
    };
    let _ = dom.world_mut().insert_one(option, new);
    if old.selected == selected {
        return false;
    }
    if let Some(select) = old.select {
        let next = selection_version(dom, select).wrapping_add(1);
        let _ = dom.world_mut().insert_one(select, SelectionVersion(next));
    }
    true
}

/// `option` of `select` has its selectedness set to true, or was added with it: in
/// a select without `multiple` that of all others is set to false (HTML §4.10.7).
fn deselect_others(dom: &mut EcsDom, select: Entity, option: Entity) -> bool {
    let others = match hinted_option(dom, select) {
        Some(other) => vec![other],
        None => list_of_options(dom, select),
    };
    remember(dom, select, option);
    let mut changed = false;
    for other in others {
        if other != option && option_state(dom, other).selected {
            changed |= assign(dom, other, false, None);
        }
    }
    changed
}

/// The *selectedness setting algorithm* (HTML §4.10.7).
///
/// At most one option is selected already, so only step 6 can change anything: at
/// display size 1, with no option selected, the first enabled one is. It is returned.
fn set_selectedness(dom: &mut EcsDom, select: Entity) -> Option<Entity> {
    if has_multiple(dom, select)
        || display_size(dom, select) != 1
        || hinted_option(dom, select).is_some()
    {
        return None;
    }
    let option = options_of(dom, select)
        .find(|step| !step.is_disabled(dom))?
        .node;
    remember(dom, select, option);
    assign(dom, option, true, None);
    Some(option)
}

/// Give each option of `select` the selectedness of its attribute and no dirtiness,
/// and run the *selectedness setting algorithm* (HTML §4.10.7).
fn select_defaults(dom: &mut EcsDom, select: Entity) -> bool {
    let multiple = has_multiple(dom, select);
    let mut last_selected = None;
    let mut first_enabled = None;
    let mut options = Vec::new();
    for step in options_of(dom, select) {
        let default = dom.has_attribute(step.node, "selected");
        if default {
            last_selected = Some(step.node);
        }
        if first_enabled.is_none() && !step.is_disabled(dom) {
            first_enabled = Some(step.node);
        }
        options.push((step.node, default));
    }
    let one = last_selected.or(first_enabled.filter(|_| display_size(dom, select) == 1));
    let mut changed = false;
    for (option, default) in options {
        let selected = if multiple {
            default
        } else {
            one == Some(option)
        };
        changed |= assign(dom, option, selected, Some(false));
    }
    if let (Some(option), false) = (one, multiple) {
        remember(dom, select, option);
    }
    changed
}

/// A subtree was just made, by a parser or as a clone, and holds no choice of a
/// script yet. Each option in it, in template contents and shadow trees too, gets
/// the state that it has after the *insertion steps* of all of them in tree order
/// (HTML §4.10.10), whatever ran while the subtree was put together. The shown label
/// of each option is kept too ([`crate::OptionLabel`]).
///
/// Returns the `template` elements of the subtree, those in template contents too.
pub fn settle_created_selects(dom: &mut EcsDom, root: Entity) -> Vec<Entity> {
    let mut selects = Vec::new();
    let mut options = Vec::new();
    let mut templates = Vec::new();
    dom.for_each_uncapped_shadow_inclusive(root, TemplateContentsWalk::Include, &mut |node| {
        match dom.html_name_among(node, &["option", "select", "template"]) {
            Some("option") => options.push(node),
            Some("select") => selects.push(node),
            Some(_) => templates.push(node),
            None => {}
        }
    });
    let mut changed = false;
    for option in options {
        let select = find_option_select(dom, option);
        let old = option_state(dom, option);
        put_state(dom, option, OptionState { select, ..old });
        if select.is_none() {
            let default = dom.has_attribute(option, "selected");
            changed |= assign(dom, option, default, Some(false));
        }
    }
    for select in selects {
        changed |= select_defaults(dom, select);
    }
    if changed {
        dom.selector_state_changed(root);
    }
    templates
}

/// The subtree of `root` was inserted into `parent` or removed from it: *update an
/// option's nearest ancestor select* (HTML §4.10.10) for each option in it.
///
/// Only an option of the same tree can get another select. One in a shadow tree or
/// in template contents keeps its own. An option of the subtree gets or loses only the
/// select around `parent`, so without one there is nothing to look for.
pub fn update_nearest_selects(dom: &mut EcsDom, root: Entity, parent: Entity) {
    let Some(select) = select_around(dom, parent) else {
        return;
    };
    let mut options = Vec::new();
    if is_html(dom, root, "option") {
        // Those below it have no select.
        options.push(root);
    } else {
        dom.traverse_descendants(root, |node| {
            if is_html(dom, node, "option") {
                options.push(node);
            }
            true
        });
    }
    let mut moved = false;
    let mut selected = Vec::new();
    for option in options {
        let old = option_state(dom, option);
        let new = if dom.get_parent(option) == Some(parent) {
            Some(select)
        } else {
            find_option_select(dom, option)
        };
        if new == old.select {
            continue;
        }
        put_state(dom, option, OptionState { select: new, ..old });
        moved = true;
        if new.is_some() && old.selected {
            selected.push(option);
        }
    }
    if !moved {
        return;
    }
    let mut changed = false;
    match selected.pop() {
        Some(last) if !has_multiple(dom, select) => {
            for option in selected {
                changed |= assign(dom, option, false, None);
            }
            changed |= deselect_others(dom, select, last);
        }
        _ => changed = set_selectedness(dom, select).is_some(),
    }
    if changed {
        dom.selector_state_changed(select);
    }
}

/// An attribute of `node` was added, set or removed (HTML §4.10.7, §4.10.9 and
/// §4.10.10, attribute change steps). `was` and `is` say whether it was there
/// before and is there now.
pub fn selectedness_attribute_changed(
    dom: &mut EcsDom,
    node: Entity,
    name: &str,
    was: bool,
    is: bool,
) {
    let was_selected = is_selected(dom, node);
    let mut others = false;
    let select = match name {
        "size" if is_html(dom, node, "select") => Some(node),
        _ if was == is => return,
        "multiple" if is_html(dom, node, "select") => {
            if is {
                let _ = dom.world_mut().remove_one::<SelectedOption>(node);
            } else {
                others = keep_first_selected(dom, node);
            }
            Some(node)
        }
        "disabled" if is_html(dom, node, "optgroup") => find_option_select(dom, node),
        "selected" | "disabled" if is_html(dom, node, "option") => {
            let state = option_state(dom, node);
            if name == "selected" && !state.dirty {
                assign(dom, node, is, None);
                others = is && deselect_others_of(dom, node);
            }
            state.select
        }
        _ => return,
    };
    settle_write(dom, node, select, was_selected, others);
}

/// The end of a write to `node`: the *selectedness setting algorithm* runs for `select`,
/// and the version moves if the selection is another one than before the write.
fn settle_write(
    dom: &mut EcsDom,
    node: Entity,
    select: Option<Entity>,
    was_selected: bool,
    others: bool,
) {
    let chosen = select.and_then(|select| set_selectedness(dom, select));
    if others
        || chosen.is_some_and(|chosen| chosen != node)
        || is_selected(dom, node) != was_selected
    {
        dom.selector_state_changed(node);
    }
}

/// [`deselect_others`] for the select of `option`.
fn deselect_others_of(dom: &mut EcsDom, option: Entity) -> bool {
    option_state(dom, option)
        .select
        .is_some_and(|select| !has_multiple(dom, select) && deselect_others(dom, select, option))
}

/// HTML §4.10.7, attribute change step 3: `multiple` was removed.
fn keep_first_selected(dom: &mut EcsDom, select: Entity) -> bool {
    let mut selected: Vec<_> = list_of_options(dom, select)
        .into_iter()
        .filter(|&option| is_selected(dom, option))
        .collect();
    if selected.is_empty() {
        return false;
    }
    let first = selected.remove(0);
    remember(dom, select, first);
    let mut changed = false;
    for option in selected {
        changed |= assign(dom, option, false, None);
    }
    changed
}

/// `select` has `option` as its only selected one, or none, and `option` is dirty:
/// the setters of `value` and `selectedIndex`, and *pick an option* (HTML §4.10.7).
pub fn choose_option(dom: &mut EcsDom, select: Entity, option: Option<Entity>) {
    let mut changed = false;
    for other in list_of_options(dom, select) {
        let chosen = option == Some(other);
        if chosen || option_state(dom, other).selected {
            changed |= assign(dom, other, chosen, chosen.then_some(true));
        }
    }
    if let Some(option) = option.filter(|_| !has_multiple(dom, select)) {
        remember(dom, select, option);
    }
    if changed {
        dom.selector_state_changed(select);
    }
}

/// The setter of `select.selectedIndex` (HTML §4.10.7).
pub fn set_selected_index(dom: &mut EcsDom, select: Entity, index: i32) {
    let option = usize::try_from(index)
        .ok()
        .and_then(|index| list_of_options(dom, select).get(index).copied());
    choose_option(dom, select, option);
}

/// The setter of `select.value` (HTML §4.10.7).
pub fn set_select_value(dom: &mut EcsDom, select: Entity, value: &DomString) {
    let option = list_of_options(dom, select)
        .into_iter()
        .find(|&option| option_value_string(dom, option) == *value);
    choose_option(dom, select, option);
}

/// The setter of `option.selected` (HTML §4.10.10).
pub fn set_option_selected(dom: &mut EcsDom, option: Entity, selected: bool) {
    let was_selected = is_selected(dom, option);
    assign(dom, option, selected, Some(true));
    let others = selected && deselect_others_of(dom, option);
    let select = option_state(dom, option).select;
    settle_write(dom, option, select, was_selected, others);
}

/// The *reset algorithm* of a select (HTML §4.10.7) without its user validity.
pub fn reset_select(dom: &mut EcsDom, select: Entity) {
    if select_defaults(dom, select) {
        dom.selector_state_changed(select);
    }
}

/// The options that a select gives entries for (HTML §4.10.22.4, *constructing the
/// entry list* step 5.6): selected and not disabled.
#[must_use]
pub fn select_entries(dom: &EcsDom, select: Entity) -> Vec<Entity> {
    options_of(dom, select)
        .filter(|step| is_selected(dom, step.node) && !step.is_disabled(dom))
        .map(|step| step.node)
        .collect()
}

/// Whether a select with the `required` attribute is *suffering from being missing*
/// (HTML §4.10.7): no option is selected, or the *placeholder label option* alone.
#[must_use]
pub fn select_is_missing(dom: &EcsDom, select: Entity) -> bool {
    let mut options = options_of(dom, select);
    let Some(first) = options.next() else {
        return true;
    };
    if options.any(|step| is_selected(dom, step.node)) {
        return false;
    }
    !is_selected(dom, first.node)
        || (first.group.is_none()
            && display_size(dom, select) == 1
            && option_value_string(dom, first.node).is_empty())
}

#[cfg(test)]
#[path = "selectedness_tests.rs"]
mod tests;
