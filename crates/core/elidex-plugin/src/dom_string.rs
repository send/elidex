//! Web IDL DOMString values shared by engine-independent bindings and ECS.

use std::borrow::Cow;
use std::hash::{Hash, Hasher};
use std::ops::Range;

/// A sequence of UTF-16 code units, including isolated surrogates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DomString(Storage);

// Every well-formed sequence uses Scalar, including the empty string.
// Keeping this invariant makes equality and hashing independent of
// the input path and lets scalar consumers borrow ordinary document text.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Storage {
    Scalar(String),
    Unpaired(Vec<u16>),
}

// Scalar keys must hash exactly like borrowed str queries. An isolated
// surrogate has no str representation, so hash its original units instead.
impl Hash for DomString {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match &self.0 {
            Storage::Scalar(text) => text.hash(state),
            Storage::Unpaired(units) => {
                // Neither a UTF-8 lead byte nor the str hash terminator.
                state.write_u8(0xfe);
                units.hash(state);
            }
        }
    }
}

impl DomString {
    /// Construct from exact code units. Preserve isolated surrogates verbatim.
    #[must_use]
    pub fn from_units(units: Vec<u16>) -> Self {
        match String::from_utf16(&units) {
            Ok(text) => Self::from(text),
            Err(_) => Self(Storage::Unpaired(units)),
        }
    }

    /// Infra ASCII lowercase, leaving all other code units intact.
    #[must_use]
    pub fn to_ascii_lowercase(&self) -> Self {
        match &self.0 {
            Storage::Scalar(s) => Self::from(s.to_ascii_lowercase()),
            Storage::Unpaired(units) => {
                let mut result = units.clone();
                for unit in &mut result {
                    if (0x41..=0x5a).contains(unit) {
                        *unit += 0x20;
                    }
                }
                Self(Storage::Unpaired(result))
            }
        }
    }

    /// Borrow the scalar representation only when no code units would be lost.
    #[must_use]
    pub fn as_scalar(&self) -> Option<&str> {
        match &self.0 {
            Storage::Scalar(text) => Some(text),
            Storage::Unpaired(_) => None,
        }
    }

    /// Length in UTF-16 code units.
    #[must_use]
    pub fn len(&self) -> usize {
        match &self.0 {
            Storage::Scalar(text) => text.encode_utf16().count(),
            Storage::Unpaired(units) => units.len(),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        matches!(&self.0, Storage::Scalar(text) if text.is_empty())
    }

    /// Iterate the exact sequence without allocating a converted string.
    pub fn units(&self) -> impl Iterator<Item = u16> + '_ {
        let (text, units): (&str, &[u16]) = match &self.0 {
            Storage::Scalar(text) => (text, &[]),
            Storage::Unpaired(units) => ("", units),
        };
        text.encode_utf16().chain(units.iter().copied())
    }

    /// Extract a range of code units. Either endpoint can fall within a pair.
    #[must_use]
    pub fn slice(&self, range: Range<usize>) -> Option<Self> {
        let count = range.end.checked_sub(range.start)?;
        if range.end > self.len() {
            return None;
        }
        Some(Self::from_units(
            self.units().skip(range.start).take(count).collect(),
        ))
    }

    /// Replace up to `count` units. An offset beyond the end leaves the
    /// value untouched. On success, return the actual number removed.
    pub fn replace(&mut self, offset: usize, count: usize, data: &Self) -> Option<usize> {
        let removed = count.min(self.len().checked_sub(offset)?);
        let mut units: Vec<_> = self.units().collect();
        units.splice(offset..offset + removed, data.units());
        *self = Self::from_units(units);
        Some(removed)
    }

    /// Append exact data, including when the join completes a surrogate pair.
    pub fn push(&mut self, other: &Self) {
        if let (Storage::Scalar(lhs), Storage::Scalar(rhs)) = (&mut self.0, &other.0) {
            lhs.push_str(rhs);
        } else {
            *self = Self::from_units(self.units().chain(other.units()).collect());
        }
    }

    /// Split on Infra ASCII whitespace without replacing isolated units.
    pub fn ascii_whitespace_tokens(&self) -> impl Iterator<Item = Self> + '_ {
        let (text, units): (&str, &[u16]) = match &self.0 {
            Storage::Scalar(s) => (s, &[]),
            Storage::Unpaired(u) => ("", u),
        };
        text.split_ascii_whitespace().map(Self::from).chain(
            units
                .split(|u| matches!(*u, 9 | 10 | 12 | 13 | 32))
                .filter(|s| !s.is_empty())
                .map(|s| Self::from_units(s.to_vec())),
        )
    }

    /// Compare a single token without allocating in the scalar case.
    #[must_use]
    pub fn contains_ascii_token(&self, token: &Self) -> bool {
        if let (Some(value), Some(needle)) = (self.as_scalar(), token.as_scalar()) {
            return value.split_ascii_whitespace().any(|part| part == needle);
        }
        self.ascii_whitespace_tokens().any(|part| part == *token)
    }

    /// Infra's strip and collapse ASCII whitespace, preserving other units.
    #[must_use]
    pub fn collapse_ascii_whitespace(&self) -> Self {
        let mut result = Vec::new();
        let mut space = false;
        for unit in self.units() {
            if matches!(unit, 9 | 10 | 12 | 13 | 32) {
                space = !result.is_empty();
            } else {
                if space {
                    result.push(32);
                    space = false;
                }
                result.push(unit);
            }
        }
        Self::from_units(result)
    }

    /// Project to scalar text, replacing each isolated surrogate with U+FFFD.
    #[must_use]
    pub fn to_scalar(&self) -> Cow<'_, str> {
        match &self.0 {
            Storage::Scalar(text) => Cow::Borrowed(text),
            Storage::Unpaired(units) => Cow::Owned(String::from_utf16_lossy(units)),
        }
    }
}

impl PartialEq<str> for DomString {
    fn eq(&self, other: &str) -> bool {
        self.as_scalar() == Some(other)
    }
}

impl PartialEq<&str> for DomString {
    fn eq(&self, other: &&str) -> bool {
        self == *other
    }
}

impl Default for DomString {
    fn default() -> Self {
        Self::from(String::new())
    }
}

impl From<String> for DomString {
    fn from(text: String) -> Self {
        Self(Storage::Scalar(text))
    }
}

impl From<&DomString> for DomString {
    fn from(text: &DomString) -> Self {
        text.clone()
    }
}

impl From<&String> for DomString {
    fn from(text: &String) -> Self {
        Self::from(text.clone())
    }
}

impl From<&str> for DomString {
    fn from(text: &str) -> Self {
        Self::from(text.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_and_rejoin_pair_preserves_each_unit() {
        let original = DomString::from("😀");
        let mut head = original.slice(0..1).unwrap();
        let tail = original.slice(1..2).unwrap();
        assert_eq!(head.units().collect::<Vec<_>>(), [0xd83d]);
        assert_eq!(tail.units().collect::<Vec<_>>(), [0xde00]);
        assert_eq!(tail.to_scalar(), "�");
        assert_ne!(tail, DomString::from("�"));
        head.push(&tail);
        assert_eq!(head, original);
        assert!(matches!(head.to_scalar(), Cow::Borrowed("😀")));
    }

    #[test]
    fn replace_validates_offset_and_clamps_count_in_units() {
        let mut text = DomString::from_units(vec![0xd800, 65, 0xdc00]);
        let original = text.clone();
        assert_eq!(text.replace(4, 0, &original), None);
        assert_eq!(text, original);
        assert_eq!(text.replace(1, 1, &DomString::default()), Some(1));
        assert!(matches!(text.0, Storage::Scalar(_)));
        assert_eq!(text.replace(1, usize::MAX, &DomString::default()), Some(1));
        assert_eq!(text.units().collect::<Vec<_>>(), [0xd800]);
    }
}
