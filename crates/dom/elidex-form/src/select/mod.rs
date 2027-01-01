//! `<select>`: what a page and the user read of it, and the keys that move its
//! selection. The selectedness itself is in `elidex-form-core`.

use elidex_ecs::{EcsDom, ElementNameQuery, Entity};
use elidex_form_core::{
    choose_option, display_size, find_option_select, list_of_options, option_value_string,
    options_of, refresh_option_label, selected_option,
};
use elidex_plugin::DomString;

use crate::FormControlState;

/// Whether a select is rendered as a closed drop-down box, which paints a label
/// in place of its options (HTML §15.5.16): without `multiple`, unless its display
/// size is greater than 1. HTML gives no rendering for a display size of 0, which
/// is a drop-down box here, and allows one for `multiple` at 1, which is not.
#[must_use]
pub fn is_drop_down_select(dom: &EcsDom, entity: Entity) -> bool {
    dom.world()
        .get::<&FormControlState>(entity)
        .is_ok_and(|control| control.kind == crate::FormControlKind::Select)
        && !dom.has_attribute(entity, "multiple")
        && display_size(dom, entity) <= 1
}

/// `select.selectedIndex` (HTML §4.10.7): the index of the first selected option,
/// or −1.
#[must_use]
pub fn select_selected_index(dom: &EcsDom, select: Entity) -> i32 {
    selected_option(dom, select).map_or(-1, |option| index_in(dom, select, option))
}

/// `select.value` (HTML §4.10.7): the value of the first selected option, or the
/// empty string.
#[must_use]
pub fn select_get_value(dom: &EcsDom, select: Entity) -> DomString {
    selected_option(dom, select)
        .map(|option| option_value_string(dom, option))
        .unwrap_or_default()
}

/// The position of `option` in the list of `select`, or −1.
fn index_in(dom: &EcsDom, select: Entity, option: Entity) -> i32 {
    list_of_options(dom, select)
        .iter()
        .position(|&node| node == option)
        .map_or(-1, idl_index)
}

/// A position in a list of options as an IDL `long`. A position above its range,
/// for which HTML has no rule, gives the greatest one.
fn idl_index(position: usize) -> i32 {
    i32::try_from(position).unwrap_or(i32::MAX)
}

/// HTML §4.10.10 option index: position in a select element's list of options.
#[must_use]
pub fn find_option_index_in_tree(dom: &EcsDom, option: Entity) -> Option<i32> {
    let select = find_option_select(dom, option)?;
    Some(index_in(dom, select, option))
}

/// The user moves the selection of `select` to the next enabled option after the
/// selected one, or before it, without wrapping. Whether the selection changed.
///
/// *Pick an option* (HTML §4.10.7) does nothing in a disabled select, and in one
/// with `multiple` it would toggle one option, which these keys do not.
pub fn navigate_select(dom: &mut EcsDom, select: Entity, forward: bool) -> bool {
    if dom.has_attribute(select, "multiple")
        || dom.has_attribute(select, "disabled")
        || crate::is_fieldset_disabled(select, dom)
    {
        return false;
    }
    let selected = selected_option(dom, select);
    let mut before = None;
    let mut passed = selected.is_none();
    let mut target = None;
    for step in options_of(dom, select) {
        if Some(step.node) == selected {
            if !forward {
                target = before;
                break;
            }
            passed = true;
        } else if !step.is_disabled(dom) {
            if forward && passed {
                target = Some(step.node);
                break;
            }
            before = Some(step.node);
        }
    }
    if target.is_some() {
        choose_option(dom, select, target);
    }
    target.is_some()
}

/// An attribute that the shown label of an option can come from has changed.
pub(super) fn refresh_label_for_attribute(dom: &mut EcsDom, node: Entity, name: &str) {
    if name == "label" && is_option(dom, node) {
        refresh_option_label(dom, node);
    } else if name == "alt" && dom.matches_element_name(node, ElementNameQuery::Html("img")) {
        refresh_ancestor_labels(dom, dom.get_parent(node));
    }
}

/// The subtree of `first` changed. DOM APIs can nest options and put arbitrary
/// wrappers between an option and its content, so each option above it is asked.
pub(super) fn refresh_ancestor_labels(dom: &mut EcsDom, first: Option<Entity>) {
    let options: Vec<Entity> = std::iter::successors(first, |&n| dom.get_parent(n))
        .take(dom.world().len() as usize)
        .filter(|&node| is_option(dom, node))
        .collect();
    for option in options {
        refresh_option_label(dom, option);
    }
}

fn is_option(dom: &EcsDom, node: Entity) -> bool {
    dom.matches_element_name(node, ElementNameQuery::Html("option"))
}

#[cfg(test)]
mod tests;
