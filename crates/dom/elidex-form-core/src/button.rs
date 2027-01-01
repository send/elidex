//! HTML §4.10.6. The display kind can stay constant while submit status changes.

use crate::{FormControlKind, FormControlState};
use elidex_ecs::{EcsDom, ElementNameQuery, Entity};
use elidex_plugin::DomString;

#[derive(Clone, Copy)]
enum ButtonType {
    Auto,
    Submit,
    Reset,
    Button,
}

// HTML §2.3.3: empty and invalid values have the missing value default.
fn parse(value: Option<&str>) -> ButtonType {
    match value {
        Some(v) if v.eq_ignore_ascii_case("submit") => ButtonType::Submit,
        Some(v) if v.eq_ignore_ascii_case("reset") => ButtonType::Reset,
        Some(v) if v.eq_ignore_ascii_case("button") => ButtonType::Button,
        _ => ButtonType::Auto,
    }
}

pub(super) fn control_kind(value: Option<&str>) -> FormControlKind {
    match parse(value) {
        ButtonType::Auto | ButtonType::Submit => FormControlKind::SubmitButton,
        ButtonType::Reset => FormControlKind::ResetButton,
        ButtonType::Button => FormControlKind::Button,
    }
}

fn button_type(dom: &EcsDom, button: Entity) -> ButtonType {
    dom.with_attribute(button, "type", |v| parse(v.and_then(DomString::as_scalar)))
}

/// HTML §4.10.6 submit button, including the predicate used by
/// §4.10.3 requestSubmit step 1.1. Disabledness and ownership are separate.
#[must_use]
pub fn is_submit_button(dom: &EcsDom, entity: Entity) -> bool {
    if dom.matches_element_name(entity, ElementNameQuery::Html("input")) {
        // Preserve the input mapping until #11-input-image-state.
        return dom
            .world()
            .get::<&FormControlState>(entity)
            .is_ok_and(|state| state.kind == FormControlKind::SubmitButton);
    }
    if !dom.matches_element_name(entity, ElementNameQuery::Html("button")) {
        return false;
    }
    match button_type(dom, entity) {
        ButtonType::Submit => true,
        ButtonType::Reset | ButtonType::Button => false,
        ButtonType::Auto => {
            !dom.has_attribute(entity, "command")
                && !dom.has_attribute(entity, "commandfor")
                && !dom.get_parent(entity).is_some_and(|parent| {
                    dom.matches_element_name(parent, ElementNameQuery::Html("select"))
                })
        }
    }
}

/// Whether `entity` is an input in the Image Button state (HTML §4.10.5.1.19), by its
/// `type` attribute. Its [`FormControlKind`] is that of a text control until
/// `#11-input-image-state`.
#[must_use]
pub fn is_image_button(dom: &EcsDom, entity: Entity) -> bool {
    dom.matches_element_name(entity, ElementNameQuery::Html("input"))
        && dom.with_attribute(entity, "type", |value| {
            value
                .and_then(DomString::as_scalar)
                .is_some_and(|value| value.eq_ignore_ascii_case("image"))
        })
}

/// HTML §4.10.6 HTMLButtonElement.type getter steps 1–5.
#[must_use]
pub fn button_type_keyword(dom: &EcsDom, button: Entity) -> &'static str {
    if is_submit_button(dom, button) {
        "submit"
    } else if matches!(button_type(dom, button), ButtonType::Reset) {
        "reset"
    } else {
        "button"
    }
}

#[cfg(test)]
#[path = "button_tests.rs"]
mod tests;
