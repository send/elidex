//! Clipboard operations for form controls.

use crate::selection;
use crate::FormControlState;

/// Copy selected text (returns the text to be placed on clipboard).
///
/// Returns empty string for password fields (security: prevent clipboard leak).
#[must_use]
pub fn clipboard_copy(state: &FormControlState) -> String {
    if state.kind == crate::FormControlKind::Password {
        return String::new();
    }
    selection::selected_text(state)
}

/// Cut selected text (removes from value, returns the text).
///
/// Returns empty string for password fields (security: prevent clipboard leak).
pub fn clipboard_cut(state: &mut FormControlState) -> String {
    if !selection::has_selection(state) || state.readonly {
        return String::new();
    }
    // Security: prevent clipboard leak from password fields.
    if state.kind == crate::FormControlKind::Password {
        return String::new();
    }
    selection::delete_selection(state)
}

/// Fallback limit on the length of the resulting value when pasting.
const MAX_PASTED_LENGTH: usize = 1_000_000;

/// Paste text at cursor position (replaces selection if any).
///
/// The text is cut at the limit (HTML §4.10.19.3), between two characters.
/// For textarea, HTML counts CRLF as one newline. This path truncates the
/// raw paste first, so CRLF consumes two places and can displace a following
/// character (`#11-textarea-edit-path-newline-normalization`).
/// Without `maxlength`, the existing text outside the selection and the
/// inserted text share a budget of one million UTF-16 code units.
pub fn clipboard_paste(state: &mut FormControlState, text: &str) {
    if state.readonly {
        return;
    }
    // An explicit maxlength can allow more than the fallback.
    let limit = state.maxlength.unwrap_or(MAX_PASTED_LENGTH);
    let text = state.start_within(limit, text);
    if text.is_empty() {
        return;
    }
    if selection::has_selection(state) {
        selection::replace_selection(state, text);
    } else {
        state.insert_at_cursor(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FormControlKind;

    fn text_state(value: &str) -> FormControlState {
        FormControlState {
            value: value.into(),
            cursor_pos: value.len(),
            ..FormControlState::default()
        }
    }

    #[test]
    fn copy_with_selection() {
        let mut s = text_state("hello");
        s.selection_start = 1;
        s.selection_end = 4;
        assert_eq!(clipboard_copy(&s), "ell");
    }

    #[test]
    fn copy_no_selection() {
        let s = text_state("hello");
        assert_eq!(clipboard_copy(&s), "");
    }

    #[test]
    fn cut_with_selection() {
        let mut s = text_state("hello");
        s.selection_start = 1;
        s.selection_end = 4;
        let cut = clipboard_cut(&mut s);
        assert_eq!(cut, "ell");
        assert_eq!(s.value, "ho");
    }

    #[test]
    fn cut_readonly() {
        let mut s = text_state("hello");
        s.readonly = true;
        s.selection_start = 0;
        s.selection_end = 5;
        let cut = clipboard_cut(&mut s);
        assert!(cut.is_empty());
        assert_eq!(s.value, "hello");
    }

    #[test]
    fn paste_at_cursor() {
        let mut s = text_state("ac");
        s.cursor_pos = 1;
        clipboard_paste(&mut s, "b");
        assert_eq!(s.value, "abc");
    }

    #[test]
    fn paste_replaces_selection() {
        let mut s = text_state("hello");
        s.selection_start = 1;
        s.selection_end = 4;
        clipboard_paste(&mut s, "XY");
        assert_eq!(s.value, "hXYo");
    }

    #[test]
    fn paste_readonly() {
        let mut s = text_state("hello");
        s.readonly = true;
        clipboard_paste(&mut s, "world");
        assert_eq!(s.value, "hello");
    }

    #[test]
    fn cut_no_selection() {
        let mut s = text_state("hello");
        let cut = clipboard_cut(&mut s);
        assert!(cut.is_empty());
    }

    #[test]
    fn password_copy_returns_empty() {
        let mut s = text_state("secret");
        s.kind = FormControlKind::Password;
        s.selection_start = 0;
        s.selection_end = 6;
        assert_eq!(clipboard_copy(&s), "");
    }

    #[test]
    fn password_cut_returns_empty() {
        let mut s = text_state("secret");
        s.kind = FormControlKind::Password;
        s.selection_start = 0;
        s.selection_end = 6;
        let cut = clipboard_cut(&mut s);
        assert!(cut.is_empty());
        // Value should not be modified.
        assert_eq!(s.value, "secret");
    }

    #[test]
    fn paste_enforces_maxlength() {
        let mut s = text_state("ab");
        s.maxlength = Some(4);
        s.cursor_pos = 2;
        clipboard_paste(&mut s, "xyz");
        // Only "xy" should be pasted (4 - 2 = 2 available).
        assert_eq!(s.value, "abxy");
    }

    #[test]
    fn paste_does_not_divide_a_character() {
        for (maxlength, expected) in [(3, "ab"), (4, "ab😀"), (5, "ab😀x")] {
            let mut s = text_state("ab");
            s.maxlength = Some(maxlength);
            s.cursor_pos = 2;
            clipboard_paste(&mut s, "😀xy");
            assert_eq!(s.value, expected, "{maxlength}");
        }
    }

    #[test]
    fn paste_maxlength_at_limit() {
        let mut s = text_state("abcd");
        s.maxlength = Some(4);
        s.cursor_pos = 4;
        clipboard_paste(&mut s, "x");
        // No room, nothing pasted.
        assert_eq!(s.value, "abcd");
    }
}
