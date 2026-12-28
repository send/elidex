//! Forgiving base64 (Infra §7).

use base64::alphabet::STANDARD as ALPHABET;
use base64::engine::general_purpose::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use base64::Engine as _;

/// The alphabet without `=`, the last bits of an incomplete group ignored.
const FORGIVING: GeneralPurpose = GeneralPurpose::new(
    &ALPHABET,
    GeneralPurposeConfig::new()
        .with_decode_allow_trailing_bits(true)
        .with_decode_padding_mode(DecodePaddingMode::RequireNone),
);

/// Forgiving-base64 encode: append the base64 of RFC 4648 §4, with its padding,
/// to `out`.
pub fn forgiving_base64_encode(data: &[u8], out: &mut String) {
    STANDARD.encode_string(data, out);
}

/// Forgiving-base64 decode, for data given as the bytes of its code points;
/// `None` is the algorithm's failure. A code point above U+007F is not in the
/// alphabet, so a caller whose data has one above U+00FF fails without a call.
#[must_use]
pub fn forgiving_base64_decode(data: &[u8]) -> Option<Vec<u8>> {
    let mut data: Vec<u8> = data
        .iter()
        .copied()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    // Step 2: one or two `=` go, and only when they complete a group of four.
    if data.len().is_multiple_of(4) {
        for _ in 0..2 {
            data.pop_if(|last| *last == b'=');
        }
    }
    // Steps 3 to 10. A remainder of one is a length no base64 has.
    FORGIVING.decode(data).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_follows_the_steps() {
        let cases: [(&str, Option<&[u8]>); 19] = [
            ("", Some(b"")),
            ("YQ==", Some(b"a")),
            ("YWI=", Some(b"ab")),
            ("YWJj", Some(b"abc")),
            // Step 1: ASCII whitespace, anywhere.
            (" Y\tW\nJ\x0Cj\r", Some(b"abc")),
            ("Y Q = =", Some(b"a")),
            // Not ASCII whitespace.
            ("YW\x0BJj", None),
            // Without padding.
            ("YQ", Some(b"a")),
            ("YWI", Some(b"ab")),
            // Step 2 needs a length that four divides.
            ("YQ=", None),
            ("YWJj=", None),
            ("YWJj==", None),
            // At most two, and only at the end.
            ("YWJj====", None),
            ("Y===", None),
            ("YQ==YQ==", None),
            // Step 3.
            ("YWJjZ", None),
            // Step 4: the URL alphabet is another one.
            ("-_-_", None),
            // Step 9: "YQ" and "YR" both give `a`.
            ("YR", Some(b"a")),
            ("YR==", Some(b"a")),
        ];
        for (data, expected) in cases {
            assert_eq!(
                forgiving_base64_decode(data.as_bytes()).as_deref(),
                expected,
                "{data:?}"
            );
        }
        assert_eq!(forgiving_base64_decode(&[b'Y', b'W', 0xE9, b'j']), None);
    }

    #[test]
    fn every_byte_goes_round() {
        let all: Vec<u8> = (0..=255).collect();
        for data in [&all[..], &all[1..], &all[2..], &[]] {
            let mut encoded = String::new();
            forgiving_base64_encode(data, &mut encoded);
            assert!(encoded.len().is_multiple_of(4));
            assert_eq!(
                forgiving_base64_decode(encoded.as_bytes()).as_deref(),
                Some(data)
            );
        }
        let mut out = "data:,".to_owned();
        forgiving_base64_encode(b"\xFB\xFF", &mut out);
        assert_eq!(out, "data:,+/8=");
    }
}
