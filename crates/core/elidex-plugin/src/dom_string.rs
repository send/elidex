//! Web IDL DOMString values shared by engine-independent bindings and ECS.

use std::borrow::Cow;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::sync::Arc;

/// A sequence of UTF-16 code units, including isolated surrogates.
#[derive(Clone)]
pub struct DomString(Storage);

// A prefix is an immutable snapshot, including when its end bisects a
// surrogate pair. Never expose the rest of the backing through Debug or Eq.
#[derive(Clone)]
enum Storage {
    Scalar(String),
    Unpaired(Vec<u16>),
    Prefix(Arc<Prefixes>, usize),
}

struct Prefixes {
    units: Vec<u16>,
    scalar: String,
    ends: Vec<(usize, Option<usize>)>,
}

#[derive(Debug, PartialEq, Eq)]
enum View<'a> {
    Scalar(&'a str),
    Unpaired(&'a [u16]),
}

impl Eq for DomString {}

impl PartialEq for DomString {
    fn eq(&self, other: &Self) -> bool {
        self.view() == other.view()
    }
}

impl std::fmt::Debug for DomString {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("DomString").field(&self.view()).finish()
    }
}

// Scalar keys must hash exactly like borrowed str queries. An isolated
// surrogate has no str representation, so hash its original units instead.
impl Hash for DomString {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self.view() {
            View::Scalar(text) => text.hash(state),
            View::Unpaired(units) => {
                // Neither a UTF-8 lead byte nor the str hash terminator.
                state.write_u8(0xfe);
                units.hash(state);
            }
        }
    }
}

// Scan each unit at most once. A cut inside a pair is unpaired, but
// the first decoding error in the complete stream is permanent.
fn scan_prefixes(
    units: impl Iterator<Item = u16>,
    cuts: &[usize],
) -> (String, Vec<(usize, Option<usize>)>) {
    let mut scalar = String::new();
    let mut ends = Vec::with_capacity(cuts.len());
    let mut offset = 0;
    for ch in char::decode_utf16(units) {
        let Ok(ch) = ch else { break };
        scalar.push(ch);
        offset += ch.len_utf16();
        while let Some(&cut) = cuts.get(ends.len()) {
            if cut > offset {
                break;
            }
            ends.push((cut, (cut == offset).then_some(scalar.len())));
        }
        if ends.len() == cuts.len() {
            break;
        }
    }
    ends.extend(cuts[ends.len()..].iter().map(|&cut| (cut, None)));
    (scalar, ends)
}

impl DomString {
    fn view(&self) -> View<'_> {
        match &self.0 {
            Storage::Scalar(text) => View::Scalar(text),
            Storage::Unpaired(units) => View::Unpaired(units),
            Storage::Prefix(data, index) => match data.ends[*index] {
                (_, Some(bytes)) => View::Scalar(&data.scalar[..bytes]),
                (end, None) => View::Unpaired(&data.units[..end]),
            },
        }
    }

    /// Return the prefixes at the requested UTF-16 offsets followed by
    /// the complete value. Intermediate values share immutable storage.
    /// Returns None unless cuts increase strictly inside the sequence.
    #[must_use]
    pub fn prefixes(units: Vec<u16>, cuts: &[usize]) -> Option<Vec<Self>> {
        if cuts.is_empty() {
            return Some(vec![Self::from_units(units)]);
        }
        let last = *cuts.last()?;
        if cuts[0] == 0 || last >= units.len() || cuts.windows(2).any(|w| w[0] >= w[1]) {
            return None;
        }
        let intermediate = units[..last].to_vec();
        let (scalar, ends) = scan_prefixes(intermediate.iter().copied(), cuts);
        let complete = Self::from_units(units);
        let data = Arc::new(Prefixes {
            units: intermediate,
            scalar,
            ends,
        });
        let mut values = Vec::with_capacity(cuts.len() + 1);
        values.extend((0..cuts.len()).map(|i| Self(Storage::Prefix(Arc::clone(&data), i))));
        values.push(complete);
        Some(values)
    }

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
        match self.view() {
            View::Scalar(s) => Self::from(s.to_ascii_lowercase()),
            View::Unpaired(units) => {
                let mut result = units.to_vec();
                for unit in &mut result {
                    if (0x41..=0x5a).contains(unit) {
                        *unit += 0x20;
                    }
                }
                Self(Storage::Unpaired(result))
            }
        }
    }

    /// Bytes of heap storage this value keeps alive. A prefix view keeps the
    /// whole storage it shares alive, and reports all of it.
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        match &self.0 {
            Storage::Scalar(text) => text.capacity(),
            Storage::Unpaired(units) => units.capacity() * size_of::<u16>(),
            Storage::Prefix(data, _) => {
                data.units.capacity() * size_of::<u16>()
                    + data.scalar.capacity()
                    + data.ends.capacity() * size_of::<(usize, Option<usize>)>()
            }
        }
    }

    /// Borrow the scalar representation only when no code units would be lost.
    #[must_use]
    pub fn as_scalar(&self) -> Option<&str> {
        match self.view() {
            View::Scalar(text) => Some(text),
            View::Unpaired(_) => None,
        }
    }

    /// Length in UTF-16 code units.
    #[must_use]
    pub fn len(&self) -> usize {
        match &self.0 {
            Storage::Scalar(text) => text.encode_utf16().count(),
            Storage::Unpaired(units) => units.len(),
            Storage::Prefix(data, index) => data.ends[*index].0,
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        matches!(self.view(), View::Scalar(""))
    }

    /// Iterate the exact sequence without allocating a converted string.
    pub fn units(&self) -> impl Iterator<Item = u16> + '_ {
        let (text, units): (&str, &[u16]) = match self.view() {
            View::Scalar(text) => (text, &[]),
            View::Unpaired(units) => ("", units),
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
        let (text, units): (&str, &[u16]) = match self.view() {
            View::Scalar(s) => (s, &[]),
            View::Unpaired(u) => ("", u),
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
        match self.view() {
            View::Scalar(text) => Cow::Borrowed(text),
            View::Unpaired(units) => Cow::Owned(String::from_utf16_lossy(units)),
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

    #[test]
    fn prefix_views_match_owned_values_at_every_cut() {
        use std::collections::hash_map::DefaultHasher;
        fn hash(value: &impl Hash) -> u64 {
            let mut h = DefaultHasher::new();
            value.hash(&mut h);
            h.finish()
        }
        for units in [
            "A é😀😀X".encode_utf16().collect::<Vec<_>>(),
            vec![65, 0xd800, 0xd800, 0xdc00, 66],
            vec![0xdc00, 65, 32, 66],
            vec![65, 0xd800, 66, 32, 67],
            vec![0xd800, 0xdc00],
            vec![],
        ] {
            let cuts: Vec<_> = (1..units.len()).collect();
            let values = DomString::prefixes(units.clone(), &cuts).unwrap();
            assert_eq!(values.len(), cuts.len() + 1);
            assert!(!matches!(values.last().unwrap().0, Storage::Prefix(..)));
            for (actual, end) in values.iter().zip(cuts.into_iter().chain([units.len()])) {
                let expected = DomString::from_units(units[..end].to_vec());
                assert_eq!(actual, &expected);
                assert_eq!(&expected, actual);
                assert_eq!(actual.len(), end);
                assert_eq!(actual.is_empty(), end == 0);
                assert_eq!(actual.as_scalar(), expected.as_scalar());
                assert_eq!(actual.to_scalar(), expected.to_scalar());
                assert_eq!(actual.to_ascii_lowercase(), expected.to_ascii_lowercase());
                assert!(actual
                    .ascii_whitespace_tokens()
                    .eq(expected.ascii_whitespace_tokens()));
                assert!(actual.units().eq(units[..end].iter().copied()));
                assert_eq!(format!("{actual:?}"), format!("{expected:?}"));
                assert_eq!(hash(actual), hash(&expected));
                if let Some(s) = actual.as_scalar() {
                    assert_eq!(hash(actual), hash(&s));
                }
                let mut edited = actual.clone();
                edited.push(&"Z".into());
                assert!(edited.units().eq(expected.units().chain([90])));
                assert_eq!(edited.replace(0, 1, &DomString::default()), Some(1));
                assert!(edited.units().eq(expected.units().chain([90]).skip(1)));
                assert_eq!(actual, &expected);
            }
        }
    }

    #[test]
    fn heap_bytes_counts_the_backing_storage() {
        assert_eq!(DomString::default().heap_bytes(), 0);
        assert!(DomString::from("a".repeat(100)).heap_bytes() >= 100);
        assert!(DomString::from_units(vec![0xd800; 100]).heap_bytes() >= 200);
        let shared = DomString::prefixes(vec![65; 100], &[1]).unwrap();
        assert!(shared[0].heap_bytes() >= 2);
    }

    #[test]
    fn prefix_cuts_are_strictly_inside_the_input() {
        for cuts in [&[0][..], &[3], &[4], &[1, 1], &[2, 1]] {
            assert!(DomString::prefixes(vec![65, 66, 67], cuts).is_none());
        }
    }

    #[test]
    fn prefix_scan_visits_split_pairs_once() {
        let cuts: Vec<_> = (1..=2048).collect();
        let mut visits = 0;
        let units = [0xd83d, 0xde00]
            .into_iter()
            .cycle()
            .take(cuts.len())
            .inspect(|_| visits += 1);
        let (_, ends) = scan_prefixes(units, &cuts);
        assert_eq!(visits, cuts.len());
        assert_eq!(ends.len(), cuts.len());
        for (end, byte) in ends {
            assert_eq!(byte, (end % 2 == 0).then_some(end * 2));
        }
        // Same footprint as the original scalar/unpaired storage.
        assert_eq!(
            size_of::<DomString>(),
            size_of::<Result<String, Vec<u16>>>()
        );
    }
}
