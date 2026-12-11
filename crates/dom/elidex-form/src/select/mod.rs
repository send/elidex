//! `<select>` element initialization and interaction.

use elidex_ecs::{Attributes, EcsDom, Entity, TagType, MAX_ANCESTOR_DEPTH};

use elidex_plugin::DomString;

use crate::{FormControlState, SelectOption};

/// HTML §4.10.10 option disabledness. [`select_selected_index`] and
/// [`select_get_value`] use this predicate for implicit default selection.
/// The DOM API also uses it to populate the live selectedOptions collection.
pub use elidex_dom_api::element::is_option_disabled;

/// HTML §4.10.10.2 "ask for a reset" implicit-default predicate.
///
/// Returns `true` when a `<select>`'s implicit default selection (the
/// first non-disabled option) is in effect: the select must not be
/// `multiple` AND its display size must be 1.  Display size = parsed
/// positive `size` attribute, defaulting to 1 when missing / "0" /
/// invalid.
///
/// Four call sites (`selectedIndex` getter / `value` getter /
/// `init_select_options` / `populate_selected_options`) must agree
/// on this gate so the surfaces stay consistent.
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
        .and_then(|a| a.get("size").and_then(|s| s.parse::<u32>().ok()))
        .filter(|&n| n > 0)
        .unwrap_or(1);
    display_size <= 1
}

/// Resolve `<select>.selectedIndex` (HTML §4.10.10.2).
///
/// Returns the index of the first option whose own `selected` content
/// attribute is set.  When no option is explicitly selected and the
/// select is in implicit-default mode (see [`select_uses_implicit_default`]),
/// returns the index of the first non-disabled option.  Returns
/// `-1.0` when the select has no usable selection.
///
/// Returns `f64` (matching the JS-observable `JsValue::Number(...)`
/// shape) rather than WebIDL-spec `long` / `i32`, so the pre-PR
/// VM-host saturation cap (`u32::MAX` → `f64::from`) is preserved
/// exactly.  The "pure hoist / no behavior change" invariant for
/// slot `#11-tags-T1-v2-drift-hoist` requires preserving the prior
/// saturation; tightening to a true WebIDL `long` (i32-clamped)
/// would be a separate intentional behaviour change.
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
/// Returns the `value` content attribute when present; otherwise
/// uses HTML-aware option text, excluding script and image subtrees and
/// stripping and collapsing ASCII whitespace.
#[must_use]
pub fn option_value_string(dom: &EcsDom, option: Entity) -> DomString {
    if let Ok(attrs) = dom.world().get::<&Attributes>(option) {
        if let Some(v) = attrs.get("value") {
            return v.into();
        }
    }
    option_text(dom, option)
}

/// Resolve `<select>.value` (HTML §4.10.10).
///
/// Returns the first selected option's value; if no option carries
/// the `selected` attribute and the select is in implicit-default
/// mode (see [`select_uses_implicit_default`]), returns the value of
/// the first non-disabled option.  Returns an empty string when no
/// usable option is found.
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
/// The first option whose value (per [`option_value_string`]) equals
/// `target` becomes selected; all other options have their `selected`
/// attribute cleared.  When no option matches, every option ends up
/// without a `selected` attribute.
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

/// Set `<select>.selectedIndex` (HTML §4.10.10 selectedIndex setter).
///
/// All `selected` attributes are cleared from the option list.  If
/// `n` is a valid in-range non-negative index, the option at that
/// index gets `selected` set; out-of-range / negative indices result
/// in no option being selected.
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

/// Find the nearest `<select>` ancestor of `option` (HTML §4.10.10).
///
/// Used by `option.form` (HTML §4.10.10 — the form owner of an
/// option is the form owner of its enclosing `<select>`, walking
/// past any `<optgroup>` or other wrapper element JS DOM mutation
/// can introduce). Bounded by `MAX_ANCESTOR_DEPTH` so a buggy
/// `appendChild` cycle-check regression cannot wedge this accessor
/// in an infinite loop. Returns `None` for detached options or
/// options whose ancestor chain doesn't reach a `<select>`.
///
/// Tag matching is ASCII case-insensitive so JS-driven creation
/// (`document.createElement("SELECT")`) is tolerated.
#[must_use]
pub fn find_option_select(dom: &EcsDom, option: Entity) -> Option<Entity> {
    let mut current = dom.get_parent(option);
    for _ in 0..MAX_ANCESTOR_DEPTH {
        let p = current?;
        let is_select = dom
            .world()
            .get::<&TagType>(p)
            .is_ok_and(|t| t.0.eq_ignore_ascii_case("select"));
        if is_select {
            return Some(p);
        }
        current = dom.get_parent(p);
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
            // Read attributes once per optgroup (L5).
            let (group_label, group_disabled) = dom
                .world()
                .get::<&Attributes>(c)
                .ok()
                .map_or((None, false), |a| {
                    (a.get("label").map(String::from), a.contains("disabled"))
                });

            let mut opt_child = dom.get_first_child(c);
            while let Some(oc) = opt_child {
                if dom.has_tag(oc, "option") {
                    let mut opt = parse_option(dom, oc, group_label.clone());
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

    // HTML spec §4.10.5: if no option is selected, select the first non-disabled
    // option — but only for single-select without explicit size > 1.
    // For `<select multiple>` or `<select size="N">` (N > 1), no auto-selection.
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

/// HTML §15.5.16 uses image alternatives when rendering the fallback label.
fn display_label(dom: &EcsDom, option: Entity) -> String {
    dom.get_attribute(option, "label")
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| html_aware_text(dom, option, true).to_scalar().into_owned())
}

/// Attribute inputs of display_label and the HTML-aware text traversal below.
pub(super) fn refresh_label_for_attribute(dom: &EcsDom, node: Entity, name: &str) {
    if name == "label" && dom.has_tag(node, "option") {
        refresh_display_label(dom, node);
    } else if name == "alt" && dom.has_tag(node, "img") && dom.is_html_namespace(node) {
        // DOM APIs can nest options and insert arbitrary wrappers between an
        // option and the image. Each cached ancestor label reads its own subtree.
        for ancestor in std::iter::successors(dom.get_parent(node), |&n| dom.get_parent(n))
            .take(dom.world().len() as usize)
        {
            if dom.has_tag(ancestor, "option") {
                refresh_display_label(dom, ancestor);
            }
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
/// Per HTML §4.10.10, #get-html-aware-text-content: strip/collapse whitespace — leading/trailing
/// whitespace is removed, and internal runs of whitespace are collapsed to a single space.
#[must_use]
pub fn option_text(dom: &EcsDom, entity: Entity) -> DomString {
    html_aware_text(dom, entity, false)
}

fn html_aware_text(dom: &EcsDom, entity: Entity, include_alt: bool) -> DomString {
    let mut units = Vec::new();
    let mut pending = dom.child_list_uncapped(entity);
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
                        units.extend(attrs.get("alt").unwrap_or_default().encode_utf16());
                    }
                }
                true
            }
            _ => false,
        });
        if !ignored {
            pending.extend(dom.child_list_uncapped(node).into_iter().rev());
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
/// disabled options per HTML spec §4.10.10.3.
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

    // Find next non-disabled option without wrapping.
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
