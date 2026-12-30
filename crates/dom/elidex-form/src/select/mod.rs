//! `<select>` element initialization and interaction.

use elidex_ecs::{Attributes, EcsDom, ElementNameQuery, Entity};

use elidex_plugin::DomString;

use crate::{FormControlState, SelectOption};

/// HTML §4.10.10 option disabledness. [`select_selected_index`] and
/// [`select_get_value`] use this predicate for implicit default selection.
/// The DOM API also uses it to populate the live selectedOptions collection.
pub use elidex_dom_api::element::is_option_disabled;

/// HTML §15.5.16. The closed single-select paints its label in place of
/// its option subtree. Keep multiple selects on the list-box path even
/// when size is one. Read live attributes as for default selection.
#[must_use]
pub fn is_drop_down_select(dom: &EcsDom, entity: Entity) -> bool {
    dom.world()
        .get::<&FormControlState>(entity)
        .is_ok_and(|control| control.kind == crate::FormControlKind::Select)
        && select_uses_implicit_default(dom, entity)
}

/// Engine predicate for the HTML §4.10.7 selectedness setting algorithm’s fallback.
///
/// Step 1 excludes multiple selects. Step 6 requires display size 1.
/// HTML parses "0" as 0. It becomes 1 here, incorrectly
/// enabling the fallback (`#11-form-numeric-attr-html-integer-parsing`).
#[must_use]
pub fn select_uses_implicit_default(dom: &EcsDom, select: Entity) -> bool {
    if dom
        .world()
        .get::<&Attributes>(select)
        .is_ok_and(|a| a.contains("multiple"))
    {
        return false;
    }
    let display_size = dom
        .world()
        .get::<&Attributes>(select)
        .ok()
        .and_then(|a| {
            a.get("size")
                .and_then(|s| elidex_plugin::html_integer::parse_html_u32(&s.to_scalar()))
        })
        .filter(|&n| n > 0)
        .unwrap_or(1);
    display_size <= 1
}

/// Resolve `<select>.selectedIndex` (HTML §4.10.7, The select element).
///
/// HTML reads live selectedness. The attribute scan and fallback here can return
/// an index after `selectedIndex = -1`, when the result should be −1
/// (`#11-select-value-split-sot`).
///
/// The VM-defined cap of `u32::MAX` lets indices exceed the IDL `long` upper
/// bound of `i32::MAX` (`#11-select-selectedindex-long-cap`).
#[must_use]
pub fn select_selected_index(dom: &EcsDom, select: Entity) -> f64 {
    let mut opts = elidex_dom_api::LiveCollection::new(
        select,
        elidex_dom_api::CollectionFilter::Options,
        elidex_dom_api::CollectionKind::HtmlCollection,
    );
    let snap = opts.snapshot(dom).to_vec();
    for (idx, opt) in snap.iter().enumerate() {
        if dom
            .world()
            .get::<&Attributes>(*opt)
            .is_ok_and(|a| a.contains("selected"))
        {
            return f64::from(u32::try_from(idx).unwrap_or(u32::MAX));
        }
    }
    if select_uses_implicit_default(dom, select) {
        for (idx, opt) in snap.iter().enumerate() {
            if !is_option_disabled(dom, *opt) {
                return f64::from(u32::try_from(idx).unwrap_or(u32::MAX));
            }
        }
    }
    -1.0
}

/// Compute a single `<option>`'s value (HTML §4.10.10).
///
/// When `value` is absent, collect HTML-aware option text and collapse ASCII
/// whitespace, excluding script contents and image alternatives (`#11-option-text-algorithm`).
#[must_use]
pub fn option_value_string(dom: &EcsDom, option: Entity) -> DomString {
    if let Ok(attrs) = dom.world().get::<&Attributes>(option) {
        if let Some(v) = attrs.get("value") {
            return v.clone();
        }
    }
    option_text(dom, option)
}

/// Resolve `<select>.value` (HTML §4.10.7, The select element).
///
/// HTML reads the first selected option's value, or the empty string if
/// none is selected. An empty value can also come from a selected option.
/// Entry construction separately checks selectedness and disabledness
/// (§4.10.22.4 step 5.6, `#11-select-single-entry-list` for the missing check).
/// This getter checks attributes and can return the first enabled option's value
/// after clearing the selection (`#11-select-value-split-sot`).
#[must_use]
pub fn select_get_value(dom: &EcsDom, select: Entity) -> DomString {
    let mut opts = elidex_dom_api::LiveCollection::new(
        select,
        elidex_dom_api::CollectionFilter::Options,
        elidex_dom_api::CollectionKind::HtmlCollection,
    );
    let snap = opts.snapshot(dom).to_vec();
    for opt in &snap {
        if dom
            .world()
            .get::<&Attributes>(*opt)
            .is_ok_and(|a| a.contains("selected"))
        {
            return option_value_string(dom, *opt);
        }
    }
    if select_uses_implicit_default(dom, select) {
        for opt in &snap {
            if !is_option_disabled(dom, *opt) {
                return option_value_string(dom, *opt);
            }
        }
    }
    DomString::default()
}

/// Set `<select>.value` (HTML §4.10.7 The select element, value setter; `#dom-select-value`).
///
/// HTML updates selectedness and marks the first match dirty. This setter changes
/// content attributes, allowing the getter fallback to report a value after a
/// nonmatching assignment (`#11-select-value-split-sot`).
pub fn select_set_value(dom: &mut EcsDom, select: Entity, target: &DomString) {
    let mut opts = elidex_dom_api::LiveCollection::new(
        select,
        elidex_dom_api::CollectionFilter::Options,
        elidex_dom_api::CollectionKind::HtmlCollection,
    );
    let snap = opts.snapshot(dom).to_vec();
    let mut found_first = false;
    for opt in &snap {
        let candidate = option_value_string(dom, *opt);
        if !found_first && &candidate == target {
            dom.set_attribute(*opt, "selected", "");
            found_first = true;
        } else {
            dom.remove_attribute(*opt, "selected");
        }
    }
}

/// Set `<select>.selectedIndex` (HTML §4.10.7, selectedIndex setter).
///
/// HTML clears selectedness and sets the matched option's selectedness and
/// dirtiness. This setter changes content attributes. With index −1 it clears
/// them all, but getters can then report a selection (`#11-select-value-split-sot`).
pub fn select_set_selected_index(dom: &mut EcsDom, select: Entity, n: i32) {
    let mut opts = elidex_dom_api::LiveCollection::new(
        select,
        elidex_dom_api::CollectionFilter::Options,
        elidex_dom_api::CollectionKind::HtmlCollection,
    );
    let snap = opts.snapshot(dom).to_vec();
    for opt in &snap {
        dom.remove_attribute(*opt, "selected");
    }
    if let Ok(idx) = usize::try_from(n) {
        if let Some(target) = snap.get(idx) {
            dom.set_attribute(*target, "selected", "");
        }
    }
}

/// The nearest ancestor select of an option (HTML §4.10.10). A `datalist`, `hr`,
/// `option` or `selectedcontent`, or a second `optgroup`, between the two means
/// that the option belongs to no select.
///
/// A valid chain of parents has each entity at most once, so the size of the
/// world ends a corrupt one.
#[must_use]
pub fn find_option_select(dom: &EcsDom, option: Entity) -> Option<Entity> {
    let is = |node, name| dom.matches_element_name(node, ElementNameQuery::Html(name));
    let mut in_optgroup = false;
    for node in std::iter::successors(dom.get_parent(option), |&node| dom.get_parent(node))
        .take(dom.world().len() as usize)
        .take_while(|&node| !dom.is_shadow_root(node))
    {
        if ["datalist", "hr", "option", "selectedcontent"]
            .iter()
            .any(|name| is(node, name))
        {
            return None;
        }
        if is(node, "optgroup") && std::mem::replace(&mut in_optgroup, true) {
            return None;
        }
        if is(node, "select") {
            return Some(node);
        }
    }
    None
}

/// HTML §4.10.10 option index: position in a select element's list of options.
#[must_use]
pub fn find_option_index_in_tree(dom: &EcsDom, option: Entity) -> Option<i32> {
    use elidex_dom_api::{CollectionFilter, CollectionKind, LiveCollection};

    let select = std::iter::successors(dom.get_parent(option), |&node| dom.get_parent(node))
        .take(dom.world().len() as usize)
        .take_while(|&node| !dom.is_shadow_root(node))
        .find(|&node| dom.is_html_namespace(node) && dom.has_tag(node, "select"))?;
    LiveCollection::new(
        select,
        CollectionFilter::Options,
        CollectionKind::HtmlCollection,
    )
    .snapshot(dom)
    .iter()
    .position(|&node| node == option)
    .map(|index| i32::try_from(index).unwrap_or(i32::MAX))
}

/// If the most recently appended option carries `selected` AND no
/// earlier selection has been recorded (`*selected_index < 0`), update
/// `*selected_index` in place to that option's position.  Returns
/// nothing — the result is signalled by the mutation.
fn try_mark_selected(options: &[crate::SelectOption], selected_index: &mut i32) {
    if options.last().is_some_and(|opt| opt.selected) && *selected_index < 0 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
        {
            *selected_index = (options.len() - 1) as i32;
        }
    }
}

/// Initialize select options by walking child `<option>` and `<optgroup>` elements.
pub fn init_select_options(dom: &EcsDom, entity: Entity, state: &mut FormControlState) {
    let mut options = Vec::new();
    let mut selected_index: i32 = -1;

    let mut child = dom.get_first_child(entity);
    while let Some(c) = child {
        if dom.has_tag(c, "option") {
            let opt = parse_option(dom, c, None);
            options.push(opt);
            try_mark_selected(&options, &mut selected_index);
        } else if dom.has_tag(c, "optgroup") {
            // HTML §4.10.9 group name steps 1–3: if the first element child
            // is a legend, use its HTML-aware text including image alternatives
            // (§4.10.10). Otherwise use the label attribute or the empty string.
            // This snapshot reads only the attribute and misses the legend
            // (#11-optgroup-display-label).
            let (group_label, group_disabled) =
                dom.world()
                    .get::<&Attributes>(c)
                    .ok()
                    .map_or((None, false), |a| {
                        (
                            a.get("label").map(|v| v.to_scalar().into_owned()),
                            a.contains("disabled"),
                        )
                    });

            let mut opt_child = dom.get_first_child(c);
            while let Some(oc) = opt_child {
                if dom.has_tag(oc, "option") {
                    let mut opt = parse_option(dom, oc, group_label.clone());
                    // HTML §4.10.10 step 2.2: a disabled parent optgroup
                    // disables this option without setting its attribute.
                    // The tag checks here omit the HTML namespace check
                    // made by is_option_disabled (#11-select-value-split-sot).
                    if group_disabled {
                        opt.disabled = true;
                    }
                    options.push(opt);
                    try_mark_selected(&options, &mut selected_index);
                }
                opt_child = dom.get_next_sibling(oc);
            }
        }
        child = dom.get_next_sibling(c);
    }

    // Guard: option count must fit in i32 for selected_index.
    if options.len() > i32::MAX as usize {
        state.options = options;
        return;
    }

    // HTML §4.10.7, selectedness setting algorithm: step 1 excludes multiple
    // selects. Step 6 requires no selection and display size 1. This comparison
    // also accepts explicit zero (#11-form-numeric-attr-html-integer-parsing).
    if selected_index < 0 && !options.is_empty() && !state.multiple && state.size <= 1 {
        for (i, opt) in options.iter().enumerate() {
            if !opt.disabled {
                #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
                {
                    selected_index = i as i32;
                }
                break;
            }
        }
    }

    if selected_index >= 0 {
        #[allow(clippy::cast_sign_loss)]
        if let Some(opt) = options.get_mut(selected_index as usize) {
            opt.selected = true;
            state.value.clone_from(&opt.value);
        }
    }

    state.selected_index = selected_index;
    state.options = options;
}

fn parse_option(dom: &EcsDom, entity: Entity, group: Option<String>) -> SelectOption {
    let attrs = dom.world().get::<&Attributes>(entity).ok();
    let value = option_value_string(dom, entity);
    let disabled = attrs.as_ref().is_some_and(|a| a.contains("disabled"));
    let selected = attrs.as_ref().is_some_and(|a| a.contains("selected"));
    SelectOption {
        entity,
        text: display_label(dom, entity),
        value,
        disabled,
        group,
        selected,
    }
}

/// HTML §15.5.16: an option with a nearest ancestor select and without
/// base appearance uses the label algorithm with includeAltText = true.
/// Under §4.10.10, a missing or empty label falls back to HTML-aware
/// text including image alternatives. The IDL label getter preserves
/// an empty attribute and excludes image alternatives on fallback.
fn display_label(dom: &EcsDom, option: Entity) -> String {
    dom.get_attribute(option, "label")
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| html_aware_text(dom, option, true))
        .to_scalar()
        .into_owned()
}

/// Attribute inputs of display_label and the HTML-aware text traversal below.
pub(super) fn refresh_label_for_attribute(dom: &EcsDom, node: Entity, name: &str) {
    if name == "label" && dom.has_tag(node, "option") {
        refresh_display_label(dom, node);
    } else if name == "alt" && dom.has_tag(node, "img") && dom.is_html_namespace(node) {
        // DOM APIs can nest options and insert arbitrary wrappers between an
        // option and the image. Each cached ancestor label reads its own subtree.
        refresh_ancestor_labels(dom, dom.get_parent(node));
    }
}

pub(super) fn refresh_ancestor_labels(dom: &EcsDom, first: Option<Entity>) {
    for ancestor in
        std::iter::successors(first, |&n| dom.get_parent(n)).take(dom.world().len() as usize)
    {
        if dom.has_tag(ancestor, "option") {
            refresh_display_label(dom, ancestor);
        }
    }
}

fn refresh_display_label(dom: &EcsDom, node: Entity) {
    let Some(select) = find_option_select(dom, node) else {
        return;
    };
    let Ok(mut state) = dom.world().get::<&mut FormControlState>(select) else {
        return;
    };
    if let Some(option) = state
        .options
        .iter_mut()
        .find(|option| option.entity == node)
    {
        option.text = display_label(dom, node);
    }
}

/// Get the text content of an `<option>` element.
///
/// HTML §4.10.10 collects eligible descendant text and collapses ASCII whitespace
/// while preserving non-breaking spaces (`#11-option-text-algorithm`).
#[must_use]
pub fn option_text(dom: &EcsDom, entity: Entity) -> DomString {
    html_aware_text(dom, entity, false)
}

fn html_aware_text(dom: &EcsDom, entity: Entity, include_alt: bool) -> DomString {
    let mut units = Vec::new();
    let mut pending = dom.children(entity);
    pending.reverse();
    while let Some(node) = pending.pop() {
        if dom
            .world()
            .get::<&elidex_ecs::PseudoElementMarker>(node)
            .is_ok()
        {
            continue;
        }
        if let Ok(text) = dom.world().get::<&elidex_ecs::TextContent>(node) {
            units.extend(text.0.units());
            continue;
        }
        let ignored = dom.with_tag_name(node, |tag| match tag {
            Some("script") => matches!(
                dom.namespace_of(node),
                elidex_ecs::Namespace::Html | elidex_ecs::Namespace::Svg
            ),
            Some("img") if dom.is_html_namespace(node) => {
                if include_alt {
                    if let Ok(attrs) = dom.world().get::<&Attributes>(node) {
                        if let Some(alt) = attrs.get("alt") {
                            units.extend(alt.units());
                        }
                    }
                }
                true
            }
            _ => false,
        });
        if !ignored {
            pending.extend(dom.children(node).into_iter().rev());
        }
    }
    DomString::from_units(units).collapse_ascii_whitespace()
}

/// Clear all `selected` flags on options.
fn clear_all_selected(state: &mut FormControlState) {
    for opt in &mut state.options {
        opt.selected = false;
    }
}

/// Select an option by index.
///
/// Programmatic selection (JS `selectedIndex = n`) is allowed even for
/// disabled options (HTML §4.10.7, selectedIndex setter).
pub fn select_option(state: &mut FormControlState, index: i32) {
    if index < 0 {
        clear_all_selected(state);
        state.selected_index = -1;
        state.value = DomString::default();
        return;
    }
    #[allow(clippy::cast_sign_loss)]
    let idx = index as usize;
    if idx < state.options.len() {
        clear_all_selected(state);
        state.options[idx].selected = true;
        state.selected_index = index;
        state.value.clone_from(&state.options[idx].value);
    }
}

/// Navigate select options with arrow keys.
///
/// Returns `true` if the selection changed.
/// Stops at the first/last option (no wraparound, per native browser behavior).
pub fn navigate_select(state: &mut FormControlState, forward: bool) -> bool {
    if state.options.is_empty() {
        return false;
    }
    let current = state.selected_index.max(0);
    #[allow(clippy::cast_sign_loss)]
    let mut idx = current as usize;
    let len = state.options.len();

    // Skip disabled entries without wrapping. This snapshot can be stale
    // after an option or optgroup disabled attribute changes, unlike the
    // live is_option_disabled check (#11-select-value-split-sot).
    loop {
        if forward {
            if idx + 1 >= len {
                return false; // Already at end.
            }
            idx += 1;
        } else {
            if idx == 0 {
                return false; // Already at start.
            }
            idx -= 1;
        }
        if !state.options[idx].disabled {
            #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
            {
                select_option(state, idx as i32);
            }
            return true;
        }
    }
}

#[cfg(test)]
mod tests;
