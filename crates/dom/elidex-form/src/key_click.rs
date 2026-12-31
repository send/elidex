//! Which keys click the focused element.

use elidex_ecs::{EcsDom, ElementNameQuery, Entity};

use crate::{FormControlKind, FormControlState};

/// Whether an uncanceled `keydown` of `key` fires a `click` at `element`, which has focus.
///
/// UI Events §3.5.6.1 has Enter and Space fire a `click` at a "state-changing element" but
/// does not define the term. This table is elidex's: Enter for a link, Enter and Space for
/// an enabled `<button>` or `<input>` that is a submit, reset or plain button.
#[must_use]
pub fn key_fires_click(dom: &EcsDom, element: Entity, key: &str) -> bool {
    let is_button = || {
        let control = dom.world().get::<&FormControlState>(element);
        control.is_ok_and(|control| {
            !control.disabled
                && matches!(
                    control.kind,
                    FormControlKind::SubmitButton
                        | FormControlKind::ResetButton
                        | FormControlKind::Button
                )
        })
    };
    let is_link = || {
        let is = |name| dom.matches_element_name(element, ElementNameQuery::Html(name));
        (is("a") || is("area")) && dom.has_attribute(element, "href")
    };
    match key {
        "Enter" => is_link() || is_button(),
        " " => is_button(),
        _ => false,
    }
}
