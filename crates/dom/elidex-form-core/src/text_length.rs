//! The length of a control's text, and the text that a user edit puts in.

use crate::{sanitize, selection, FormControlKind, FormControlState};

/// The UTF-16 code units of `text`: one for a character, and a second for each of the
/// characters whose UTF-8 form has four bytes.
fn code_units(text: &str) -> usize {
    // In chunks that a byte can count, so that the compiler can use vector instructions.
    let in_chunk = |chunk: &[u8]| {
        let units = chunk
            .iter()
            .map(|byte| u8::from(byte & 0xC0 != 0x80) + u8::from(*byte >= 0xF0))
            .sum::<u8>();
        usize::from(units)
    };
    text.as_bytes().chunks(127).map(in_chunk).sum()
}

impl FormControlState {
    /// The length of the API value, which `maxlength` and `minlength` measure (HTML
    /// §4.10.19.3, §4.10.19.4): its UTF-16 code units, a newline of a textarea as one.
    pub(crate) fn api_value_length(&self) -> usize {
        code_units(&self.value())
    }

    /// Put `text` in the place of the selection, or at the cursor, as the user types,
    /// pastes or commits it. Returns whether it did: if no character of `text` has room,
    /// the value and the selection stay.
    ///
    /// The text is cut where `maxlength` has no room for the next character (HTML
    /// §4.10.19.3), with a newline of a textarea as one (§4.10.11).
    pub fn insert_user_text(&mut self, text: &str) -> bool {
        let normalized;
        let mut text = text;
        if self.kind == FormControlKind::TextArea && text.contains('\r') {
            normalized = sanitize::normalize_newlines(text);
            text = &normalized;
        }
        text = self.start_within_limit(text);
        if text.is_empty() {
            return false;
        }
        if selection::has_selection(self) {
            self.replace_selection(text);
        } else {
            self.insert_at_cursor(text);
        }
        true
    }

    /// The `maxlength` that applies: a number has none (HTML §4.10.5.1.12).
    pub(crate) fn length_limit(&self) -> Option<usize> {
        self.maxlength
            .filter(|_| self.kind != FormControlKind::Number)
    }

    /// The longest start of `text` that can take the place of the selection. A character
    /// of two code units is not divided.
    fn start_within_limit<'text>(&self, text: &'text str) -> &'text str {
        let Some(limit) = self.length_limit() else {
            return text;
        };
        let (start, end) = self.safe_selection_range();
        let value = self.value();
        let mut length = code_units(&value[..start]) + code_units(&value[end..]);
        let end = text
            .char_indices()
            .find(|(_, character)| {
                length += character.len_utf16();
                length > limit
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

    /// The value after `text` is put in, and whether it was.
    fn put_in(mut state: FormControlState, limit: usize, text: &str) -> (String, bool) {
        state.maxlength = Some(limit);
        let inserted = state.insert_user_text(text);
        (state.value().into_owned(), inserted)
    }

    #[test]
    fn the_length_counts_code_units() {
        for (kind, value, length) in [
            (FormControlKind::TextInput, "", 0),
            (FormControlKind::TextInput, "aあ", 2),
            (FormControlKind::TextInput, "a\u{FFFF}é", 3),
            (FormControlKind::TextInput, "a😀", 3),
            (FormControlKind::TextArea, "a\r\n😀\r", 5),
        ] {
            assert_eq!(state(kind, value).api_value_length(), length, "{value:?}");
        }
        for character in ["a", "é", "あ", "😀"] {
            for count in [126, 127, 128, 255, 1000] {
                let text = character.repeat(count);
                assert_eq!(
                    super::code_units(&text),
                    text.encode_utf16().count(),
                    "{count}"
                );
            }
        }
    }

    #[test]
    fn whole_characters_within_the_limit_get_in() {
        for (value, limit, text, expected) in [
            ("ab", 4, "xyz", "abxy"),
            ("ab", 2, "x", "ab"),
            ("ab", 1, "x", "ab"),
            ("a", 3, "😀x", "a😀"),
            ("a", 2, "😀x", "a"),
            ("a", 3, "x😀", "ax"),
            ("😀", 3, "xy", "😀x"),
            ("a", 9, "xy", "axy"),
            ("a", 9, "", "a"),
        ] {
            let state = state(FormControlKind::TextInput, value);
            let expected = (expected.to_owned(), expected != value);
            assert_eq!(put_in(state, limit, text), expected, "{value} {limit}");
        }
    }

    #[test]
    fn a_newline_of_a_textarea_is_one() {
        for (value, limit, text, expected) in [
            ("", 4, "😀\r\nx", "😀\nx"),
            ("", 3, "😀\r\nx", "😀\n"),
            ("a\r\n", 4, "\r\r\n", "a\n\n\n"),
        ] {
            let (value, _) = put_in(state(FormControlKind::TextArea, value), limit, text);
            assert_eq!(value, expected, "{limit}");
        }
        let mut state = state(FormControlKind::TextArea, "");
        assert!(state.insert_user_text("a\r\nb"));
        assert_eq!(state.cursor_pos, 3);
    }

    #[test]
    fn the_selection_makes_room_and_stays_if_nothing_gets_in() {
        for (text, expected, selection) in [
            ("xyz", "axyb", (3, 3)),
            ("😀z", "a😀b", (5, 5)),
            ("", "a😀b", (1, 5)),
        ] {
            let mut state = state(FormControlKind::TextInput, "a😀b");
            state.maxlength = Some(4);
            state.set_selection_range(1, 5, SelectionDirection::None);
            assert_eq!(state.insert_user_text(text), !text.is_empty());
            assert_eq!(state.value, expected, "{text}");
            assert_eq!(state.safe_selection_range(), selection, "{text}");
        }
        let mut state = state(FormControlKind::TextInput, "a");
        state.maxlength = Some(1);
        state.set_selection_range(0, 1, SelectionDirection::None);
        assert!(!state.insert_user_text("😀"));
        assert_eq!(state.value, "a");
        assert_eq!(state.safe_selection_range(), (0, 1));
    }

    #[test]
    fn a_number_has_no_maxlength() {
        for (kind, expected) in [
            (FormControlKind::Number, "1234"),
            (FormControlKind::TextInput, "1"),
        ] {
            let (value, _) = put_in(state(kind, "1"), 1, "234");
            assert_eq!(value, expected);
        }
    }
}
