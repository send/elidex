//! Which of the keys that scroll a page the focused element uses itself.

use elidex_dom_api::focus::is_first_summary_of_details;
use elidex_ecs::{EcsDom, ElementNameQuery, Entity};

use crate::{FormControlKind, FormControlState};

/// Whether `element`, which has focus, uses `key`, one of the keys that scroll a page: an
/// arrow key, Page Up, Page Down, Home, End or Space. The page does not scroll then, also
/// when the key changes nothing, as an arrow key at the last option of a `select`.
///
/// UI Events leaves the default actions of these keys to the implementation. This table is
/// elidex's: what edits or moves a value uses all of them, a radio button the arrow keys and
/// Space, and what Space presses only Space. A key in a frame belongs to the document of the
/// frame.
#[must_use]
pub fn uses_scroll_key(dom: &EcsDom, element: Entity, key: &str) -> bool {
    if dom.is_contenteditable(element)
        || dom.matches_element_name(element, ElementNameQuery::Html("iframe"))
    {
        return true;
    }
    if let Ok(control) = dom.world().get::<&FormControlState>(element) {
        return control_uses_scroll_key(control.kind, key);
    }
    key == " " && is_first_summary_of_details(dom, element)
}

fn control_uses_scroll_key(kind: FormControlKind, key: &str) -> bool {
    match kind {
        FormControlKind::TextInput
        | FormControlKind::Password
        | FormControlKind::TextArea
        | FormControlKind::Email
        | FormControlKind::Url
        | FormControlKind::Tel
        | FormControlKind::Search
        | FormControlKind::Select
        | FormControlKind::Number
        | FormControlKind::Range
        | FormControlKind::Date
        | FormControlKind::DatetimeLocal
        | FormControlKind::Time
        | FormControlKind::Week
        | FormControlKind::Month => true,
        FormControlKind::Radio => key == " " || key.starts_with("Arrow"),
        FormControlKind::Checkbox
        | FormControlKind::SubmitButton
        | FormControlKind::ResetButton
        | FormControlKind::Button
        | FormControlKind::Color
        | FormControlKind::File => key == " ",
        FormControlKind::Hidden
        | FormControlKind::Output
        | FormControlKind::Meter
        | FormControlKind::Progress => false,
    }
}
