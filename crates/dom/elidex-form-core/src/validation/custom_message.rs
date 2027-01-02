//! The custom validity error message (HTML §4.10.21.1), set with
//! `setCustomValidity()` (§4.10.21.3).

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::DomString;

use crate::sanitize::with_lf_newlines;

/// The custom validity error message of an element. It is never empty: an element
/// with the empty string as its message has no component.
///
/// It is a component of its own and not part of the form state, because an element
/// without a value, such as a `fieldset`, has one too.
pub(super) struct CustomValidityMessage(DomString);

/// The `setCustomValidity(error)` steps (HTML §4.10.21.3): keep `error` with its
/// newlines normalized. The empty string removes the message.
pub fn set_custom_validity(dom: &mut EcsDom, element: Entity, error: &DomString) {
    if error.is_empty() {
        // An element without a message has no component to remove.
        let _ = dom.world_mut().remove_one::<CustomValidityMessage>(element);
        return;
    }
    let message = DomString::from_units(with_lf_newlines(error.units()).collect());
    // Only a despawned element refuses the component, and it keeps no message.
    let _ = dom
        .world_mut()
        .insert_one(element, CustomValidityMessage(message));
}

/// The message of `element`, if it has one.
pub(super) fn custom_message(dom: &EcsDom, element: Entity) -> Option<DomString> {
    dom.world()
        .get::<&CustomValidityMessage>(element)
        .ok()
        .map(|message| message.0.clone())
}
