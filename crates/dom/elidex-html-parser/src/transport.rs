//! Lossless scalar transport for html5ever. Decode only completed RcDom
//! fields, after tree-builder name comparisons and adjacent text merging.
//! See docs/plans/2026-12-text-characterdata-markup.md §2 for the proof.
use crate::Markup;
use elidex_plugin::DomString;
use std::borrow::Cow;

// HTML numeric references remap 0x80 to the euro sign. Named references
// cannot produce this control either. Escape literal occurrences as well.
const MARK: char = '\u{80}';
const LITERAL: char = '\u{e800}';

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Transport {
    Scalar,
    Escaped,
}

impl Transport {
    pub(crate) fn prepare(input: Markup<'_>) -> (Self, Cow<'_, str>) {
        Self::prepare_with_context(input, false)
    }

    pub(crate) fn prepare_with_context(
        input: Markup<'_>,
        escape_context: bool,
    ) -> (Self, Cow<'_, str>) {
        match input {
            Markup::Scalar(s) if escape_context => (Self::Escaped, Self::Escaped.context(s)),
            Markup::Scalar(s) => (Self::Scalar, Cow::Borrowed(s)),
            Markup::Units(s) => (Self::Escaped, Cow::Owned(encode(s.units()))),
        }
    }

    pub(crate) fn context(self, s: &str) -> Cow<'_, str> {
        if self == Self::Escaped && s.contains(MARK) {
            Cow::Owned(encode(s.encode_utf16()))
        } else {
            Cow::Borrowed(s)
        }
    }

    pub(crate) fn context_value(self, value: &DomString) -> Cow<'_, str> {
        match value.as_scalar() {
            Some(s) => self.context(s),
            None => {
                debug_assert!(self == Self::Escaped);
                Cow::Owned(encode(value.units()))
            }
        }
    }

    pub(crate) fn text(self, s: &str) -> DomString {
        if self == Self::Scalar || !s.contains(MARK) {
            return DomString::from(s);
        }
        let mut units = Vec::with_capacity(s.len());
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            if c == MARK {
                units.push(match chars.next() {
                    Some(LITERAL) => 0x80,
                    Some(c @ '\u{e000}'..='\u{e7ff}') => {
                        u16::try_from(u32::from(c) - 0x800).unwrap()
                    }
                    _ => unreachable!("incomplete escape in completed RcDom field"),
                });
            } else {
                units.extend_from_slice(c.encode_utf16(&mut [0; 2]));
            }
        }
        DomString::from_units(units)
    }

    pub(crate) fn project(self, s: &str) -> Cow<'_, str> {
        if self == Self::Escaped && s.contains(MARK) {
            Cow::Owned(self.text(s).to_scalar().into_owned())
        } else {
            Cow::Borrowed(s)
        }
    }
}

fn encode(units: impl Iterator<Item = u16>) -> String {
    let mut text = String::new();
    for point in char::decode_utf16(units) {
        match point {
            Ok(MARK) => text.extend([MARK, LITERAL]),
            Ok(c) => text.push(c),
            Err(e) => {
                let suffix = u32::from(e.unpaired_surrogate()) + 0x800;
                text.extend([MARK, char::from_u32(suffix).unwrap()]);
            }
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_chunks_keep_pairs_and_all_payload_scalars() {
        let mut units = vec![0xd800, 0x80, 0xd83d, 0xde00, 0xdc00];
        units.extend(0xe000..=0xe800);
        let encoded = encode(units.chunks(1).flatten().copied());
        assert_eq!(
            Transport::Escaped
                .text(&encoded)
                .units()
                .collect::<Vec<_>>(),
            units
        );
    }
}
