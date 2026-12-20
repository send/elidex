//! Text selection management for form controls.

use crate::util::{next_char_boundary, prev_char_boundary};
use crate::FormControlState;

/// Errors from the HTML §4.10.20 range replacement steps.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SetRangeTextError {
    UnsupportedControl,
    ReversedRange,
}

impl FormControlState {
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
        let value = self.value();
        let offset = |u| crate::util::utf16_to_byte_offset(&value, u);
        let start = start.map_or(current_start, offset);
        let end = end.map_or(current_end, offset);
        self.set_selection(start, end);
        self.replace_selection_units(replacement);
        Ok(())
    }
}

/// Extend selection in the given direction.
///
/// Per HTML §4.10.20: updates `selectionDirection` to "forward" or "backward".
pub fn extend_selection(state: &mut FormControlState, forward: bool) {
    if forward {
        if state.cursor_pos < state.value().len() {
            let next = next_char_boundary(&state.value(), state.cursor_pos);
            state.cursor_pos = next;
            state.selection_end = next;
        }
        state.selection_direction = crate::SelectionDirection::Forward;
    } else if state.cursor_pos > 0 {
        let prev = prev_char_boundary(&state.value(), state.cursor_pos);
        state.cursor_pos = prev;
        state.selection_end = prev;
        state.selection_direction = crate::SelectionDirection::Backward;
    } else {
        state.selection_direction = crate::SelectionDirection::Backward;
    }
}

/// Select all text in the control.
pub fn select_all(state: &mut FormControlState) {
    state.selection_start = 0;
    state.selection_end = state.value().len();
    state.cursor_pos = state.value().len();
}

/// Collapse selection to the cursor position.
pub fn collapse_selection(state: &mut FormControlState) {
    state.selection_start = state.cursor_pos;
    state.selection_end = state.cursor_pos;
}

/// Returns `true` if there is an active selection.
#[must_use]
pub fn has_selection(state: &FormControlState) -> bool {
    state.selection_start != state.selection_end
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
    state.cursor_pos = start;
    state.selection_start = start;
    state.selection_end = start;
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
            state.set_selection(start, start + 1);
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
            state.set_selection(3, 4);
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
        state.set_selection(4, 5);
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
        assert_eq!(s.selection_end, 1);
        assert_eq!(s.cursor_pos, 1);
    }

    #[test]
    fn collapse_resets_selection() {
        let mut s = text_state("abc");
        s.selection_start = 0;
        s.selection_end = 3;
        s.cursor_pos = 1;
        collapse_selection(&mut s);
        assert!(!has_selection(&s));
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
}
