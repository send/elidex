//! Text selection management for form controls.

use std::cmp::Ordering;

use crate::util::snap_to_char_boundary;
use crate::util::{next_char_boundary, prev_char_boundary};
use crate::{FormControlState, SelectionDirection};

/// Errors from the HTML §4.10.20 range replacement steps.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SetRangeTextError {
    UnsupportedControl,
    ReversedRange,
}

impl FormControlState {
    /// HTML §4.10.20, "set the selection range" steps 3 to 5, with byte offsets.
    /// They are moved back to a character boundary, or to the end of the value.
    ///
    /// The text entry cursor goes to the end that moves when the selection is
    /// extended: the start of a backward selection, else the end.
    pub fn set_selection_range(&mut self, start: usize, end: usize, direction: SelectionDirection) {
        let (start, end) = {
            let value = self.value();
            let end = snap_to_char_boundary(&value, end);
            (snap_to_char_boundary(&value, start).min(end), end)
        };
        (self.selection_start, self.selection_end) = (start, end);
        self.selection_direction = direction;
        self.cursor_pos = match direction {
            SelectionDirection::Backward => start,
            SelectionDirection::None | SelectionDirection::Forward => end,
        };
    }

    /// HTML §4.10.20, `selectionStart` setter, steps 2 to 4, with a byte offset: an end
    /// before `start` moves there, and the direction stays.
    pub fn set_selection_start(&mut self, start: usize) {
        let end = self.selection_end.max(start);
        self.set_selection_range(start, end, self.selection_direction);
    }

    /// HTML §4.10.20, `selectionEnd` setter, step 2, with a byte offset: the direction
    /// stays, and a start behind `end` moves there.
    pub fn set_selection_end(&mut self, end: usize) {
        self.set_selection_range(self.selection_start, end, self.selection_direction);
    }

    /// HTML §4.10.20, `selectionDirection` setter, step 2: both ends stay.
    pub fn set_selection_direction(&mut self, direction: SelectionDirection) {
        self.set_selection_range(self.selection_start, self.selection_end, direction);
    }

    /// Put the text entry cursor at `pos`, with no selection.
    pub fn set_cursor(&mut self, pos: usize) {
        self.set_selection_range(pos, pos, SelectionDirection::None);
    }

    /// Move the end of the selection at which the cursor is to `pos`. The other
    /// end stays, and is the start of the result or its end.
    pub fn extend_selection_to(&mut self, pos: usize) {
        let (start, end) = self.safe_selection_range();
        let fixed = match self.selection_direction {
            SelectionDirection::Backward => end,
            SelectionDirection::None | SelectionDirection::Forward => start,
        };
        match pos.cmp(&fixed) {
            Ordering::Less => self.set_selection_range(pos, fixed, SelectionDirection::Backward),
            Ordering::Equal => self.set_cursor(pos),
            Ordering::Greater => self.set_selection_range(fixed, pos, SelectionDirection::Forward),
        }
    }

    /// HTML §4.10.20 steps 1–10, after Web IDL argument conversion.
    /// Explicit offsets are UTF-16 code units. The stored selection is in bytes.
    ///
    /// # Errors
    /// Unsupported controls fail before setting the dirty flag. A reversed
    /// explicit range fails after setting it, before clamping either offset.
    pub fn set_range_text(
        &mut self,
        replacement: &elidex_plugin::DomString,
        start: Option<usize>,
        end: Option<usize>,
    ) -> Result<(), SetRangeTextError> {
        if !self.kind.supports_selection() {
            return Err(SetRangeTextError::UnsupportedControl);
        }
        self.dirty_value = true;
        if matches!((start, end), (Some(a), Some(b)) if a > b) {
            return Err(SetRangeTextError::ReversedRange);
        }
        let (current_start, current_end) = self.safe_selection_range();
        let old_api_value = self.api_value();
        let value = self.value();
        let offset = |u| crate::util::utf16_to_byte_offset(&value, u);
        let start = start.map_or(current_start, offset);
        let end = end.map_or(current_end, offset);
        self.set_selection_range(start, end, SelectionDirection::None);
        self.replace_selection_units(replacement);
        self.user_edited &= self.api_value() == old_api_value;
        Ok(())
    }
}

/// Extend the selection by one character forward or backward.
pub fn extend_selection(state: &mut FormControlState, forward: bool) {
    let cursor = state.safe_cursor_pos();
    let step = if forward {
        next_char_boundary
    } else {
        prev_char_boundary
    };
    let pos = step(&state.value(), cursor);
    state.extend_selection_to(pos);
}

/// HTML §4.10.20, `select()` step 2: set the selection range with 0 and infinity.
pub fn select_all(state: &mut FormControlState) {
    state.set_selection_range(0, usize::MAX, SelectionDirection::None);
}

/// Returns `true` if there is an active selection.
#[must_use]
pub fn has_selection(state: &FormControlState) -> bool {
    state.selection_start != state.selection_end
}

/// The count of Unicode scalars of the value that an edit over the selection keeps.
pub(crate) fn chars_outside_selection(state: &FormControlState) -> usize {
    let (start, end) = state.safe_selection_range();
    let selected = state.value()[start..end].chars().count();
    state.char_count.saturating_sub(selected)
}

/// Get the selected text.
#[must_use]
pub fn selected_text(state: &FormControlState) -> String {
    let (start, end) = state.safe_selection_range();
    state.value()[start..end].to_owned()
}

/// Delete the current selection and return the deleted text.
pub fn delete_selection(state: &mut FormControlState) -> String {
    let (start, end) = state.safe_selection_range();
    let deleted = state.value()[start..end].to_owned();
    state.edit_value(start..end, &elidex_plugin::DomString::default());
    state.set_cursor(start);
    state.update_char_count();
    deleted
}

/// Replace the current selection with the given text.
pub fn replace_selection(state: &mut FormControlState, text: &str) {
    state.replace_selection(text);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_state(value: &str) -> FormControlState {
        FormControlState {
            value: value.into(),
            char_count: value.chars().count(),
            ..FormControlState::default()
        }
    }

    #[test]
    fn textarea_splice_keeps_api_newlines_on_both_sides() {
        for (raw, replacement, expected) in [
            ("\rX\n", "", "\n\n"),
            ("\rX\n", "\n\r", "\n\n\n\n"),
            ("\r\rX\n", "\r\n", "\n\n\n\n"),
        ] {
            let mut state = FormControlState {
                kind: crate::FormControlKind::TextArea,
                ..FormControlState::default()
            };
            state.set_value(raw.to_owned());
            let start = state.value().find('X').unwrap();
            state.set_selection_range(start, start + 1, SelectionDirection::None);
            state.replace_selection(replacement);
            assert_eq!(state.api_value(), expected);
        }
    }

    #[test]
    fn typing_and_paste_replace_between_surrogates() {
        for paste in [false, true] {
            let mut state = FormControlState {
                kind: crate::FormControlKind::TextArea,
                ..FormControlState::default()
            };
            state.set_dom_value(elidex_plugin::DomString::from_units(vec![
                0xd800, 65, 0xdc00,
            ]));
            state.set_selection_range(3, 4, SelectionDirection::None);
            if paste {
                crate::clipboard_paste(&mut state, "B");
            } else {
                assert_eq!(
                    crate::form_control_key_input_action(&mut state, "B", "KeyB"),
                    crate::KeyAction::Consumed
                );
            }
            assert_eq!(
                state.value.units().collect::<Vec<_>>(),
                [0xd800, 66, 0xdc00]
            );
        }
    }

    #[test]
    fn textarea_range_replacement_keeps_unedited_raw_units() {
        let mut state = FormControlState {
            kind: crate::FormControlKind::TextArea,
            ..FormControlState::default()
        };
        state.set_dom_value(elidex_plugin::DomString::from_units(vec![
            13, 10, 0xd800, 65, 13, 10,
        ]));
        assert_eq!(
            state.api_value().units().collect::<Vec<_>>(),
            [10, 0xd800, 65, 10]
        );
        state.set_selection_range(4, 5, SelectionDirection::None);
        state.replace_selection("B");
        assert_eq!(
            state.value.units().collect::<Vec<_>>(),
            [13, 10, 0xd800, 66, 13, 10]
        );
        assert_eq!(
            state.api_value().units().collect::<Vec<_>>(),
            [10, 0xd800, 66, 10]
        );
    }

    #[test]
    fn select_all_text() {
        let mut s = text_state("hello");
        select_all(&mut s);
        assert_eq!(s.selection_start, 0);
        assert_eq!(s.selection_end, 5);
        assert!(has_selection(&s));
    }

    #[test]
    fn selected_text_returns_range() {
        let mut s = text_state("hello");
        s.selection_start = 1;
        s.selection_end = 4;
        assert_eq!(selected_text(&s), "ell");
    }

    #[test]
    fn delete_selection_removes_text() {
        let mut s = text_state("hello");
        s.selection_start = 1;
        s.selection_end = 4;
        let deleted = delete_selection(&mut s);
        assert_eq!(deleted, "ell");
        assert_eq!(s.value, "ho");
        assert_eq!(s.cursor_pos, 1);
    }

    #[test]
    fn replace_selection_inserts_text() {
        let mut s = text_state("hello");
        s.selection_start = 1;
        s.selection_end = 4;
        replace_selection(&mut s, "XY");
        assert_eq!(s.value, "hXYo");
        assert_eq!(s.cursor_pos, 3);
    }

    #[test]
    fn extend_selection_forward() {
        let mut s = text_state("abc");
        s.cursor_pos = 1;
        s.selection_start = 1;
        s.selection_end = 1;
        extend_selection(&mut s, true);
        assert_eq!(s.selection_end, 2);
        assert_eq!(s.cursor_pos, 2);
    }

    #[test]
    fn extend_selection_backward() {
        let mut s = text_state("abc");
        s.cursor_pos = 2;
        s.selection_start = 2;
        s.selection_end = 2;
        extend_selection(&mut s, false);
        assert_eq!((s.selection_start, s.selection_end), (1, 2));
        assert_eq!(s.cursor_pos, 1);
    }

    #[test]
    fn no_selection_initially() {
        let s = text_state("abc");
        assert!(!has_selection(&s));
        assert_eq!(selected_text(&s), "");
    }

    #[test]
    fn delete_empty_selection() {
        let mut s = text_state("abc");
        let deleted = delete_selection(&mut s);
        assert!(deleted.is_empty());
        assert_eq!(s.value, "abc");
    }

    #[test]
    fn reversed_selection() {
        let mut s = text_state("hello");
        s.selection_start = 4;
        s.selection_end = 1;
        assert_eq!(selected_text(&s), "ell");
    }

    #[test]
    fn delete_selection_updates_char_count() {
        let mut s = text_state("hello");
        s.selection_start = 1;
        s.selection_end = 4;
        delete_selection(&mut s);
        assert_eq!(s.char_count, 2); // "ho"
    }

    #[test]
    fn replace_selection_updates_char_count() {
        let mut s = text_state("hello");
        s.selection_start = 1;
        s.selection_end = 4;
        replace_selection(&mut s, "XY");
        assert_eq!(s.char_count, 4); // "hXYo"
    }

    #[test]
    fn extend_at_boundary() {
        let mut s = text_state("ab");
        s.cursor_pos = 2;
        s.selection_start = 2;
        s.selection_end = 2;
        extend_selection(&mut s, true);
        // At end, should not move.
        assert_eq!(s.cursor_pos, 2);
    }
    fn ends(state: &FormControlState) -> (usize, usize, SelectionDirection, usize) {
        (
            state.selection_start,
            state.selection_end,
            state.selection_direction,
            state.cursor_pos,
        )
    }

    #[test]
    fn the_selection_range_decides_the_cursor() {
        use SelectionDirection::{Backward, Forward, None};
        // "é" is two bytes, from 1 to 3.
        for (range, expected) in [
            ((1, 4, None), (1, 4, None, 4)),
            ((1, 4, Forward), (1, 4, Forward, 4)),
            ((1, 4, Backward), (1, 4, Backward, 1)),
            // With the end before the start, both are at the end.
            ((4, 1, None), (1, 1, None, 1)),
            ((4, 1, Backward), (1, 1, Backward, 1)),
            // Behind the value, and inside a character.
            ((3, 99, None), (3, 5, None, 5)),
            ((99, 99, Backward), (5, 5, Backward, 5)),
            ((2, 4, Backward), (1, 4, Backward, 1)),
        ] {
            let mut s = text_state("aébc");
            s.set_selection_range(range.0, range.1, range.2);
            assert_eq!(ends(&s), expected, "{range:?}");
        }
    }

    #[test]
    fn setting_one_part_of_the_selection_keeps_the_others() {
        use SelectionDirection::{Backward, Forward, None};
        type Set = fn(&mut FormControlState);
        let cases: [(Set, _); 6] = [
            (|s| s.set_selection_start(2), (2, 3, Backward, 2)),
            (|s| s.set_selection_start(4), (4, 4, Backward, 4)),
            (|s| s.set_selection_end(4), (1, 4, Backward, 1)),
            (|s| s.set_selection_end(0), (0, 0, Backward, 0)),
            (|s| s.set_selection_direction(Forward), (1, 3, Forward, 3)),
            (|s| s.set_selection_direction(None), (1, 3, None, 3)),
        ];
        for (index, (set, expected)) in cases.into_iter().enumerate() {
            let mut s = text_state("abcdef");
            s.set_selection_range(1, 3, Backward);
            set(&mut s);
            assert_eq!(ends(&s), expected, "case {index}");
        }
    }

    #[test]
    fn select_all_puts_the_cursor_at_the_end() {
        let mut s = text_state("abc");
        s.set_selection_range(0, 2, SelectionDirection::Backward);
        select_all(&mut s);
        assert_eq!(ends(&s), (0, 3, SelectionDirection::None, 3));
    }

    #[test]
    fn set_cursor_drops_the_selection() {
        let mut s = text_state("abc");
        s.set_selection_range(0, 2, SelectionDirection::Backward);
        s.set_cursor(1);
        assert_eq!(ends(&s), (1, 1, SelectionDirection::None, 1));
    }

    #[test]
    fn extending_keeps_the_other_end() {
        use SelectionDirection::{Backward, Forward, None};
        let mut s = text_state("abcdef");
        s.set_cursor(3);
        for (pos, expected) in [
            (5, (3, 5, Forward, 5)),
            (1, (1, 3, Backward, 1)),
            (2, (2, 3, Backward, 2)),
            (3, (3, 3, None, 3)),
            (4, (3, 4, Forward, 4)),
        ] {
            s.extend_selection_to(pos);
            assert_eq!(ends(&s), expected);
        }
        s.set_cursor(3);
        for (forward, expected) in [
            (false, (2, 3, Backward, 2)),
            (true, (3, 3, None, 3)),
            (true, (3, 4, Forward, 4)),
        ] {
            extend_selection(&mut s, forward);
            assert_eq!(ends(&s), expected);
        }
    }

    #[test]
    fn range_replacement_leaves_the_cursor_behind_the_new_text() {
        let mut s = text_state("abcdef");
        s.set_selection_range(0, 6, SelectionDirection::Backward);
        s.set_range_text(&"XY".into(), Some(1), Some(3)).unwrap();
        assert_eq!(s.value, "aXYdef");
        assert_eq!(ends(&s), (3, 3, SelectionDirection::None, 3));
    }
}
