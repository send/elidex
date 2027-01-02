//! The value, the text and the label of an option (HTML §4.10.10).

use elidex_ecs::{Attributes, EcsDom, ElementNameQuery, Entity};
use elidex_plugin::DomString;

use crate::find_option_select;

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
        let is = |query| dom.matches_element_name(node, query);
        if is(ElementNameQuery::Html("img")) {
            if include_alt {
                dom.with_attribute(node, "alt", |alt| {
                    units.extend(alt.into_iter().flat_map(DomString::units));
                });
            }
            continue;
        }
        if !is(ElementNameQuery::Html("script")) && !is(ElementNameQuery::Svg("script")) {
            pending.extend(dom.children(node).into_iter().rev());
        }
    }
    DomString::from_units(units).collapse_ascii_whitespace()
}

/// The label of an option as its select shows it (HTML §15.5.16), kept for layout and
/// paint. An option in no list of options has none. [`with_option_label`] reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionLabel(String);

impl OptionLabel {
    /// The label of `option` as it is now.
    pub(crate) fn of(dom: &EcsDom, option: Entity) -> Self {
        Self(label(dom, option))
    }
}

/// The label algorithm with includeAltText = true (HTML §4.10.10): a missing or empty
/// label attribute falls back to HTML-aware text including image alternatives. The
/// IDL label getter preserves an empty attribute and excludes image alternatives.
fn label(dom: &EcsDom, option: Entity) -> String {
    dom.get_attribute(option, "label")
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| html_aware_text(dom, option, true))
        .to_scalar()
        .into_owned()
}

/// The select, the subtree or the `label` attribute of `option` may have changed.
pub fn refresh_option_label(dom: &mut EcsDom, option: Entity) {
    if find_option_select(dom, option).is_none() {
        let _ = dom.world_mut().remove_one::<OptionLabel>(option);
        return;
    }
    let label = OptionLabel::of(dom, option);
    let _ = dom.world_mut().insert_one(option, label);
}

/// Read the shown label of `option`.
pub fn with_option_label<R>(dom: &EcsDom, option: Entity, read: impl FnOnce(&str) -> R) -> R {
    match dom.world().get::<&OptionLabel>(option) {
        Ok(kept) => read(&kept.0),
        // It is in no list, or nothing has changed since it was made.
        Err(_) => read(&label(dom, option)),
    }
}
