//! Shared character boundary utilities for form controls.

/// Find the byte offset of the previous character boundary.
#[must_use]
pub fn prev_char_boundary(s: &str, pos: usize) -> usize {
    let mut p = pos.min(s.len()).saturating_sub(1);
    while p > 0 && !s.is_char_boundary(p) {
        p -= 1;
    }
    p
}

/// Find the byte offset of the next character boundary.
#[must_use]
pub fn next_char_boundary(s: &str, pos: usize) -> usize {
    let mut p = pos.min(s.len()).saturating_add(1);
    while p < s.len() && !s.is_char_boundary(p) {
        p += 1;
    }
    p.min(s.len())
}

/// Snap a byte position to the nearest valid char boundary (rounding down).
#[must_use]
pub fn snap_to_char_boundary(s: &str, pos: usize) -> usize {
    let pos = pos.min(s.len());
    let mut p = pos;
    while p > 0 && !s.is_char_boundary(p) {
        p -= 1;
    }
    p
}

/// Convert a byte offset to a UTF-16 code unit offset.
///
/// Each char in the string contributes 1 or 2 UTF-16 code units (surrogate pairs
/// for chars above U+FFFF). Returns the UTF-16 offset corresponding to the given
/// byte position.
#[must_use]
pub fn byte_offset_to_utf16(s: &str, byte_pos: usize) -> usize {
    let byte_pos = snap_to_char_boundary(s, byte_pos);
    s[..byte_pos].chars().map(char::len_utf16).sum()
}

/// Convert a UTF-16 code unit offset to a byte offset.
///
/// Returns the byte position corresponding to the given UTF-16 code unit index.
/// If `utf16_pos` exceeds the string length in UTF-16 units, returns `s.len()`.
///
/// An offset that falls *inside* a surrogate pair (i.e. between the two UTF-16
/// code units of an astral character) cannot be represented as a UTF-8 byte
/// offset, so it is snapped **down** to the byte boundary at the start of that
/// character — the same direction [`byte_offset_to_utf16`] /
/// [`snap_to_char_boundary`] round, keeping the byte↔UTF-16 mapping
/// self-consistent. (Whole-character offsets are exact and unaffected.)
/// Exact preservation of a mid-surrogate code-unit offset is impossible
/// with byte storage and is deferred to UTF-16-internal selection
/// storage (slot `#11-selection-mid-surrogate-fidelity`).
#[must_use]
pub fn utf16_to_byte_offset(s: &str, utf16_pos: usize) -> usize {
    let mut utf16_count = 0;
    for (byte_idx, ch) in s.char_indices() {
        if utf16_count >= utf16_pos {
            return byte_idx;
        }
        // If `utf16_pos` lands strictly inside this character (a split
        // surrogate pair), snap down to this character's start boundary
        // rather than overshooting to the next character.
        if utf16_count + ch.len_utf16() > utf16_pos {
            return byte_idx;
        }
        utf16_count += ch.len_utf16();
    }
    s.len()
}

/// Map an edit in the textarea API value's projected UTF-8 bytes to raw units.
/// CRLF contributes one API byte and two raw units. An isolated surrogate
/// contributes three projected bytes and one raw unit.
/// PM 1635 leaves “text control の selection の offset が surrogate のペアの内側を指す時”
/// with `#11-textarea-edit-path-newline-normalization`.
pub(crate) fn textarea_raw_range(
    raw: &elidex_plugin::DomString,
    selection: std::ops::Range<usize>,
) -> std::ops::Range<usize> {
    let mut input = raw.units().peekable();
    let mut bytes = 0;
    let mut units = 0;
    let mut start = None;
    while let Some(unit) = input.next() {
        let (width, count) = match unit {
            13 if input.next_if_eq(&10).is_some() => (1, 2),
            0xd800..=0xdbff if input.next_if(|u| (0xdc00..=0xdfff).contains(u)).is_some() => (4, 2),
            0..=0x7f => (1, 1),
            0x80..=0x7ff => (2, 1),
            _ => (3, 1),
        };
        if selection.start < bytes + width {
            start.get_or_insert(units);
        }
        if selection.end < bytes + width {
            break;
        }
        bytes += width;
        units += count;
    }
    start.unwrap_or(units)..units
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textarea_edit_preserves_units_outside_normalized_range() {
        let mut raw = elidex_plugin::DomString::from_units(vec![13, 10, 0xd800, 65, 13, 10]);
        let span = textarea_raw_range(&raw, 4..5);
        assert_eq!(span, 3..4);
        raw.replace(span.start, span.len(), &"B".into()).unwrap();
        assert_eq!(
            raw.units().collect::<Vec<_>>(),
            [13, 10, 0xd800, 66, 13, 10]
        );
        assert_eq!(textarea_raw_range(&raw, 0..1), 0..2);
        assert_eq!(textarea_raw_range(&raw, 1..4), 2..3);
    }

    #[test]
    fn utf16_ascii() {
        let s = "hello";
        assert_eq!(byte_offset_to_utf16(s, 0), 0);
        assert_eq!(byte_offset_to_utf16(s, 3), 3);
        assert_eq!(byte_offset_to_utf16(s, 5), 5);
        assert_eq!(utf16_to_byte_offset(s, 0), 0);
        assert_eq!(utf16_to_byte_offset(s, 3), 3);
        assert_eq!(utf16_to_byte_offset(s, 5), 5);
    }

    #[test]
    fn utf16_bmp_chars() {
        // "あいう" — each char is 3 bytes UTF-8 and 1 UTF-16 code unit.
        let s = "あいう";
        assert_eq!(s.len(), 9); // 3 chars × 3 bytes
        assert_eq!(byte_offset_to_utf16(s, 0), 0);
        assert_eq!(byte_offset_to_utf16(s, 3), 1); // after 'あ'
        assert_eq!(byte_offset_to_utf16(s, 6), 2); // after 'い'
        assert_eq!(byte_offset_to_utf16(s, 9), 3); // after 'う'

        assert_eq!(utf16_to_byte_offset(s, 0), 0);
        assert_eq!(utf16_to_byte_offset(s, 1), 3);
        assert_eq!(utf16_to_byte_offset(s, 2), 6);
        assert_eq!(utf16_to_byte_offset(s, 3), 9);
    }

    #[test]
    fn utf16_surrogate_pair() {
        // U+20BB7 (𠮷) — 4 bytes UTF-8, 2 UTF-16 code units (surrogate pair).
        let s = "𠮷";
        assert_eq!(s.len(), 4);
        assert_eq!(byte_offset_to_utf16(s, 0), 0);
        assert_eq!(byte_offset_to_utf16(s, 4), 2); // 2 UTF-16 code units

        assert_eq!(utf16_to_byte_offset(s, 0), 0);
        assert_eq!(utf16_to_byte_offset(s, 2), 4);
    }

    #[test]
    fn utf16_mixed() {
        // "a𠮷b" — 'a' (1 byte, 1 unit), '𠮷' (4 bytes, 2 units), 'b' (1 byte, 1 unit)
        let s = "a𠮷b";
        assert_eq!(s.len(), 6);
        assert_eq!(byte_offset_to_utf16(s, 0), 0); // before 'a'
        assert_eq!(byte_offset_to_utf16(s, 1), 1); // after 'a'
        assert_eq!(byte_offset_to_utf16(s, 5), 3); // after '𠮷' (1 + 2)
        assert_eq!(byte_offset_to_utf16(s, 6), 4); // after 'b'

        assert_eq!(utf16_to_byte_offset(s, 0), 0);
        assert_eq!(utf16_to_byte_offset(s, 1), 1);
        assert_eq!(utf16_to_byte_offset(s, 3), 5);
        assert_eq!(utf16_to_byte_offset(s, 4), 6);
    }

    #[test]
    fn utf16_beyond_end() {
        let s = "hi";
        assert_eq!(byte_offset_to_utf16(s, 100), 2);
        assert_eq!(utf16_to_byte_offset(s, 100), 2);
    }

    #[test]
    fn utf16_split_surrogate_pair_snaps_to_char_start() {
        // An offset that lands inside a surrogate pair is not representable
        // as a UTF-8 byte offset → snap DOWN to the char's start boundary.
        let s = "𠮷"; // 4 bytes, 2 units (single surrogate pair)
        assert_eq!(utf16_to_byte_offset(s, 1), 0); // mid-pair → start of '𠮷'

        let s = "a𠮷b"; // 'a' 1u, '𠮷' 2u (bytes 1..5), 'b' 1u
        assert_eq!(utf16_to_byte_offset(s, 2), 1); // mid-pair → start of '𠮷', not byte 5
                                                   // Whole-character offsets remain exact (regression guard).
        assert_eq!(utf16_to_byte_offset(s, 1), 1);
        assert_eq!(utf16_to_byte_offset(s, 3), 5);
    }
}
