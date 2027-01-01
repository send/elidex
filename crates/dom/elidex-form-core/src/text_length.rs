//! The length of a control's text, and the text that `maxlength` lets in.

use crate::FormControlState;

impl FormControlState {
    /// The length of the API value, which `maxlength` and `minlength` measure (HTML
    /// §4.10.19.3, §4.10.19.4): its UTF-16 code units, a newline of a textarea as one.
    pub(crate) fn api_value_length(&self) -> usize {
        self.value().encode_utf16().count()
    }

    /// The longest start of `text` that can take the place of the selection with at most
    /// `limit` code units in the value. A character of two code units is not divided.
    #[must_use]
    pub fn start_within<'text>(&self, limit: usize, text: &'text str) -> &'text str {
        let (start, end) = self.safe_selection_range();
        let value = self.value();
        let kept = [&value[..start], &value[end..]].map(|part| part.encode_utf16().count());
        let mut free = limit.saturating_sub(kept[0] + kept[1]);
        let end = text
            .char_indices()
            .find(|(_, character)| {
                let rest = free.checked_sub(character.len_utf16());
                free = rest.unwrap_or(free);
                rest.is_none()
            })
            .map_or(text.len(), |(at, _)| at);
        &text[..end]
    }
}

#[cfg(test)]
mod tests {
    use crate::{FormControlKind, FormControlState, SelectionDirection};

    fn state(kind: FormControlKind, value: &str) -> FormControlState {
        let mut state = FormControlState {
            kind,
            ..FormControlState::default()
        };
        state.set_value(value.to_owned());
        state
    }

    #[test]
    fn the_length_counts_code_units() {
        for (kind, value, length) in [
            (FormControlKind::TextInput, "", 0),
            (FormControlKind::TextInput, "aあ", 2),
            (FormControlKind::TextInput, "a😀", 3),
            (FormControlKind::TextArea, "a\r\n😀\r", 5),
        ] {
            assert_eq!(state(kind, value).api_value_length(), length, "{value:?}");
        }
    }

    #[test]
    fn a_start_has_whole_characters_within_the_limit() {
        for (value, limit, text, expected) in [
            ("ab", 4, "xyz", "xy"),
            ("ab", 2, "x", ""),
            ("ab", 1, "x", ""),
            ("a", 3, "😀x", "😀"),
            ("a", 2, "😀x", ""),
            ("a", 3, "x😀", "x"),
            ("😀", 3, "xy", "x"),
            ("a", 9, "xy", "xy"),
        ] {
            let state = state(FormControlKind::TextInput, value);
            assert_eq!(state.start_within(limit, text), expected, "{value} {limit}");
        }
    }

    #[test]
    fn the_selection_makes_room() {
        let mut state = state(FormControlKind::TextInput, "a😀b");
        state.set_selection_range(1, 5, SelectionDirection::None);
        assert_eq!(state.start_within(4, "xyz"), "xy");
        assert_eq!(state.start_within(4, "😀z"), "😀");
    }
}
