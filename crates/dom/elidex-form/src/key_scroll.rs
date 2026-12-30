//! Which of the keys that scroll a page a form control uses itself.

use crate::FormControlKind;

/// Whether a control of `kind` uses `key`, one of the keys that scroll a page: an arrow key,
/// Page Up, Page Down, Home, End or Space. It then does so also when the key changes nothing,
/// as an arrow key at the last option of a `select`.
///
/// No specification names the keys that scroll, nor whose they are. This table is elidex's:
/// what edits or moves a value uses all of them, a radio button the arrow keys and Space, and
/// what Space presses only Space.
#[must_use]
pub fn control_uses_scroll_key(kind: FormControlKind, key: &str) -> bool {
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
