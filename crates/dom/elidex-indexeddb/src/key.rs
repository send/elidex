//! IDB key types with W3C-specified ordering and binary serialization.
//!
//! Key order (W3C `IndexedDB` 3.0 §2.4 "compare two keys"):
//!   number (0x01) < date (0x02) < string (0x03) < binary (0x04) < array (0x05)
//!
//! Number/Date encoding: IEEE 754 big-endian with sign-flip so that
//! memcmp on the encoded bytes preserves numeric order.

use std::cmp::Ordering;

/// Type tags for binary serialization. Ordering matches W3C key comparison.
const TAG_NUMBER: u8 = 0x01;
const TAG_DATE: u8 = 0x02;
const TAG_STRING: u8 = 0x03;
const TAG_BINARY: u8 = 0x04;
const TAG_ARRAY: u8 = 0x05;
/// Sentinel byte marking the end of an array (must be < `TAG_NUMBER` so
/// a shorter array compares less than a longer one with the same prefix).
const TAG_ARRAY_END: u8 = 0x00;
/// Sentinel for end-of-string (0x0000 in UTF-16, encoded as 2 zero bytes).
const STRING_TERMINATOR: [u8; 2] = [0x00, 0x00];
/// Follows the 0x0000 of a U+0000 inside a string.  After a terminator come the
/// end of the key, `TAG_ARRAY_END` or a tag, all less than 0xFF: the two are told
/// apart, and a string sorts before a longer one that goes on with U+0000.
const NUL_MARK: [u8; 2] = [0xFF, 0xFF];
/// Sentinel for the end of a binary key.
const BINARY_TERMINATOR: u8 = 0x00;
/// Follows a 0x00 byte inside a binary key, as [`NUL_MARK`] does in a string.
const ZERO_MARK: u8 = 0xFF;

/// Maximum nesting depth for array keys (prevents stack overflow from malicious input).
pub(crate) const MAX_KEY_DEPTH: usize = 64;

/// An `IndexedDB` key value.
///
/// Implements the W3C `IndexedDB` 3.0 key ordering:
/// `Number < Date < String < Binary < Array`.
#[derive(Debug, Clone, PartialEq)]
pub enum IdbKey {
    /// IEEE 754 number, never NaN (§2.4; the infinities are keys).
    Number(f64),
    /// Date as milliseconds since Unix epoch (same encoding as Number, different tag).
    Date(f64),
    /// The UTF-16 code units of a string, unpaired surrogates included.
    String(Vec<u16>),
    /// A byte sequence.
    Binary(Vec<u8>),
    /// Array of sub-keys (nested arrays allowed per spec).
    Array(Vec<IdbKey>),
}

impl IdbKey {
    /// A string key.
    #[must_use]
    pub fn string(s: &str) -> Self {
        Self::String(s.encode_utf16().collect())
    }

    /// Returns the type tag used in binary serialization.
    fn tag(&self) -> u8 {
        match self {
            Self::Number(_) => TAG_NUMBER,
            Self::Date(_) => TAG_DATE,
            Self::String(_) => TAG_STRING,
            Self::Binary(_) => TAG_BINARY,
            Self::Array(_) => TAG_ARRAY,
        }
    }

    /// Serialize this key to a byte vector suitable for `SQLite` BLOB comparison.
    ///
    /// The encoding preserves W3C key ordering under lexicographic byte comparison.
    pub fn serialize(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        self.serialize_into(&mut buf, 0);
        buf
    }

    fn serialize_into(&self, buf: &mut Vec<u8>, depth: usize) {
        buf.push(self.tag());
        match self {
            Self::Number(v) | Self::Date(v) => {
                encode_f64(*v, buf);
            }
            Self::String(s) => {
                // Encode as UTF-16 big-endian code units + 0x0000 terminator.
                // No length prefix: memcmp compares code units first,
                // and the terminator ensures shorter prefixes sort less.
                for u in s {
                    buf.extend_from_slice(&u.to_be_bytes());
                    if *u == 0 {
                        buf.extend_from_slice(&NUL_MARK);
                    }
                }
                buf.extend_from_slice(&STRING_TERMINATOR);
            }
            Self::Binary(bytes) => {
                for &b in bytes {
                    buf.push(b);
                    if b == 0 {
                        buf.push(ZERO_MARK);
                    }
                }
                buf.push(BINARY_TERMINATOR);
            }
            Self::Array(items) if depth < MAX_KEY_DEPTH => {
                // No count prefix: elements are serialized inline,
                // followed by TAG_ARRAY_END (0x00). Since TAG_ARRAY_END < TAG_NUMBER,
                // a shorter prefix array sorts less than a longer one.
                for item in items {
                    item.serialize_into(buf, depth + 1);
                }
                buf.push(TAG_ARRAY_END);
            }
            Self::Array(_) => {
                // Depth exceeded — serialize as empty array
                buf.push(TAG_ARRAY_END);
            }
        }
    }

    /// Deserialize a key from a byte slice. Returns `None` on malformed input.
    pub fn deserialize(data: &[u8]) -> Option<Self> {
        let (key, consumed) = Self::deserialize_at(data, 0, 0)?;
        if consumed == data.len() {
            Some(key)
        } else {
            None // trailing bytes
        }
    }

    fn deserialize_at(data: &[u8], offset: usize, depth: usize) -> Option<(Self, usize)> {
        if depth > MAX_KEY_DEPTH {
            return None;
        }
        let tag = *data.get(offset)?;
        let pos = offset + 1;

        match tag {
            TAG_NUMBER => {
                let v = decode_f64(data, pos)?;
                Some((Self::Number(v), pos + 8))
            }
            TAG_DATE => {
                let v = decode_f64(data, pos)?;
                Some((Self::Date(v), pos + 8))
            }
            TAG_STRING => {
                // Read UTF-16 BE code units until a 0x0000 without the mark
                let mut units = Vec::new();
                let mut cursor = pos;
                loop {
                    let hi = *data.get(cursor)?;
                    let lo = *data.get(cursor + 1)?;
                    cursor += 2;
                    if hi == 0 && lo == 0 {
                        if !data[cursor..].starts_with(&NUL_MARK) {
                            break; // terminator
                        }
                        cursor += NUL_MARK.len();
                    }
                    units.push(u16::from_be_bytes([hi, lo]));
                }
                Some((Self::String(units), cursor))
            }
            TAG_BINARY => {
                // Read bytes until a 0x00 without the mark
                let mut bytes = Vec::new();
                let mut cursor = pos;
                loop {
                    let b = *data.get(cursor)?;
                    cursor += 1;
                    if b == 0 {
                        if data.get(cursor) != Some(&ZERO_MARK) {
                            break; // terminator
                        }
                        cursor += 1;
                    }
                    bytes.push(b);
                }
                Some((Self::Binary(bytes), cursor))
            }
            TAG_ARRAY => {
                // Terminator-based: read elements until TAG_ARRAY_END (0x00)
                let mut cursor = pos;
                let mut items = Vec::new();
                loop {
                    let next_tag = *data.get(cursor)?;
                    if next_tag == TAG_ARRAY_END {
                        cursor += 1;
                        break;
                    }
                    let (item, next) = Self::deserialize_at(data, cursor, depth + 1)?;
                    items.push(item);
                    cursor = next;
                }
                Some((Self::Array(items), cursor))
            }
            _ => None, // unknown tag
        }
    }
}

/// IEEE 754 sign-flip encoding: flip all bits if negative, else flip sign bit only.
/// This makes lexicographic byte comparison match numeric order.
fn encode_f64(v: f64, buf: &mut Vec<u8>) {
    // Normalize -0.0 to 0.0 so serialized form matches IDB key equality.  A
    // stored -0 is then read back as 0, a defect against §7.3 "convert a key to
    // a value" (`#11-idb-negative-zero-key-reads-back-as-zero`).
    let v = if v == 0.0 { 0.0 } else { v };
    let bits = v.to_bits();
    let encoded = if v.is_sign_negative() {
        !bits // flip all bits for negative numbers
    } else {
        bits ^ (1u64 << 63) // flip sign bit for positive numbers and zero
    };
    buf.extend_from_slice(&encoded.to_be_bytes());
}

fn decode_f64(data: &[u8], offset: usize) -> Option<f64> {
    let bytes: [u8; 8] = data.get(offset..offset + 8)?.try_into().ok()?;
    let encoded = u64::from_be_bytes(bytes);
    let bits = if encoded & (1u64 << 63) == 0 {
        !encoded // was negative — flip all bits back
    } else {
        encoded ^ (1u64 << 63) // was positive — flip sign bit back
    };
    Some(f64::from_bits(bits))
}

// -- Ordering --

impl Eq for IdbKey {}

impl PartialOrd for IdbKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for IdbKey {
    fn cmp(&self, other: &Self) -> Ordering {
        // Different types: compare by tag (number < date < string < binary < array)
        let tag_ord = self.tag().cmp(&other.tag());
        if tag_ord != Ordering::Equal {
            return tag_ord;
        }

        // Same type: compare values
        match (self, other) {
            (Self::Number(a), Self::Number(b)) | (Self::Date(a), Self::Date(b)) => cmp_f64(*a, *b),
            // By code unit, and by byte; a shorter prefix is less.
            (Self::String(a), Self::String(b)) => a.cmp(b),
            (Self::Binary(a), Self::Binary(b)) => a.cmp(b),
            (Self::Array(a), Self::Array(b)) => {
                for (x, y) in a.iter().zip(b.iter()) {
                    let ord = x.cmp(y);
                    if ord != Ordering::Equal {
                        return ord;
                    }
                }
                a.len().cmp(&b.len())
            }
            _ => unreachable!("same tag guarantees same variant"),
        }
    }
}

/// Total ordering for f64 — NaN sorts as less than everything (should not appear
/// in valid IDB keys, but we handle it defensively).
fn cmp_f64(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b).unwrap_or_else(|| {
        // At least one is NaN
        match (a.is_nan(), b.is_nan()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => unreachable!(),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_ordering() {
        let num = IdbKey::Number(1.0);
        let date = IdbKey::Date(1.0);
        let string = IdbKey::string("a");
        let binary = IdbKey::Binary(vec![]);
        let array = IdbKey::Array(vec![]);

        assert!(num < date);
        assert!(date < string);
        assert!(string < binary);
        assert!(binary < array);
    }

    #[test]
    fn number_ordering() {
        let neg = IdbKey::Number(-100.0);
        let zero = IdbKey::Number(0.0);
        let pos = IdbKey::Number(42.5);
        let large = IdbKey::Number(1e18);

        assert!(neg < zero);
        assert!(zero < pos);
        assert!(pos < large);
    }

    #[test]
    fn negative_zero_equals_positive_zero() {
        // IEEE 754: -0.0 == 0.0 in IDB key comparison
        assert_eq!(
            IdbKey::Number(-0.0).cmp(&IdbKey::Number(0.0)),
            Ordering::Equal
        );
    }

    #[test]
    fn string_ordering() {
        let a = IdbKey::string("a");
        let b = IdbKey::string("b");
        let ab = IdbKey::string("ab");

        assert!(a < ab);
        assert!(ab < b);
    }

    #[test]
    fn array_ordering() {
        let a1 = IdbKey::Array(vec![IdbKey::Number(1.0)]);
        let a2 = IdbKey::Array(vec![IdbKey::Number(2.0)]);
        let a12 = IdbKey::Array(vec![IdbKey::Number(1.0), IdbKey::Number(2.0)]);

        assert!(a1 < a12); // shorter prefix is less
        assert!(a12 < a2); // first element differs
    }

    #[test]
    fn serialize_roundtrip_number() {
        for v in [0.0, -0.0, 1.0, -1.0, f64::MIN, f64::MAX, 1e-300, -1e-300] {
            let key = IdbKey::Number(v);
            let bytes = key.serialize();
            let decoded = IdbKey::deserialize(&bytes).unwrap();
            assert_eq!(key, decoded, "roundtrip failed for {v}");
        }
    }

    #[test]
    fn serialize_roundtrip_date() {
        let key = IdbKey::Date(1_700_000_000_000.0);
        let bytes = key.serialize();
        let decoded = IdbKey::deserialize(&bytes).unwrap();
        assert_eq!(key, decoded);
    }

    #[test]
    fn serialize_roundtrip_string() {
        let key = IdbKey::string("hello world");
        let bytes = key.serialize();
        let decoded = IdbKey::deserialize(&bytes).unwrap();
        assert_eq!(key, decoded);
    }

    #[test]
    fn serialize_roundtrip_empty_string() {
        let key = IdbKey::string("");
        let bytes = key.serialize();
        let decoded = IdbKey::deserialize(&bytes).unwrap();
        assert_eq!(key, decoded);
    }

    #[test]
    fn serialize_roundtrip_array() {
        let key = IdbKey::Array(vec![
            IdbKey::Number(42.0),
            IdbKey::string("test"),
            IdbKey::Array(vec![IdbKey::Date(0.0)]),
        ]);
        let bytes = key.serialize();
        let decoded = IdbKey::deserialize(&bytes).unwrap();
        assert_eq!(key, decoded);
    }

    #[test]
    fn serialize_roundtrip_empty_array() {
        let key = IdbKey::Array(vec![]);
        let bytes = key.serialize();
        let decoded = IdbKey::deserialize(&bytes).unwrap();
        assert_eq!(key, decoded);
    }

    #[test]
    fn serialized_byte_order_matches_key_order() {
        // Verify that memcmp on serialized bytes gives the same ordering as Ord
        let keys = vec![
            IdbKey::Number(-1e10),
            IdbKey::Number(-1.0),
            IdbKey::Number(0.0),
            IdbKey::Number(1.0),
            IdbKey::Number(1e10),
            IdbKey::Date(0.0),
            IdbKey::Date(1e15),
            IdbKey::string(""),
            IdbKey::string("a"),
            IdbKey::string("b"),
            IdbKey::Binary(vec![]),
            IdbKey::Binary(vec![0]),
            IdbKey::Binary(vec![255]),
            IdbKey::Array(vec![]),
            IdbKey::Array(vec![IdbKey::Number(1.0)]),
        ];

        for i in 0..keys.len() {
            for j in (i + 1)..keys.len() {
                let a_bytes = keys[i].serialize();
                let b_bytes = keys[j].serialize();
                assert!(
                    a_bytes < b_bytes,
                    "byte order mismatch: {:?} should < {:?}",
                    keys[i],
                    keys[j]
                );
            }
        }
    }

    /// Strings with U+0000 and U+FFFF, by themselves and in arrays, in key
    /// order: the bytes read back as the same key and sort in the same order.
    #[test]
    fn a_string_that_holds_u0000_reads_back_and_sorts() {
        let s = IdbKey::string;
        let strings = [
            "",
            "\0",
            "\0\0",
            "\0\u{1}",
            "\0a",
            "\0\u{FFFF}",
            "\u{1}",
            "a",
            "a\0",
            "a\0\0",
            "a\0b",
            "a\0\u{FFFF}",
            "a\u{1}",
            "a\u{FFFF}",
            "a\u{FFFF}\0",
            "b",
            "\u{FFFF}",
        ];
        let mut keys: Vec<_> = strings.iter().map(|v| s(v)).collect();
        for v in strings {
            keys.push(IdbKey::Array(vec![s(v)]));
            keys.push(IdbKey::Array(vec![s(v), IdbKey::Array(vec![])]));
            keys.push(IdbKey::Array(vec![s(v), IdbKey::Number(1.0)]));
            keys.push(IdbKey::Array(vec![s(v), s("")]));
            keys.push(IdbKey::Array(vec![IdbKey::Array(vec![s(v)]), s("\0")]));
        }
        for a in &keys {
            assert_eq!(IdbKey::deserialize(&a.serialize()).as_ref(), Some(a));
            for b in &keys {
                assert_eq!(
                    a.serialize().cmp(&b.serialize()),
                    a.cmp(b),
                    "byte order mismatch: {a:?} and {b:?}"
                );
            }
        }
        // §2.4: by code unit, and a shorter array before a longer one.
        for (less, greater) in [("a", "a\0"), ("a\0", "a\0b"), ("a\0b", "a\u{1}")] {
            assert!(s(less) < s(greater), "{less:?} {greater:?}");
        }
        assert!(IdbKey::Array(vec![s("a"), IdbKey::Number(1.0)]) < IdbKey::Array(vec![s("a\0")]));
    }

    /// Binary keys with 0x00 and 0xFF, by themselves and in arrays, beside keys
    /// of the other types: the bytes read back as the same key and sort as
    /// `Ord` does.
    #[test]
    fn a_binary_key_reads_back_and_sorts() {
        let values: [&[u8]; 14] = [
            &[],
            &[0],
            &[0, 0],
            &[0, 0, 0xFF],
            &[0, 1],
            &[0, 0xFF],
            &[0, 0xFF, 0],
            &[1],
            &[1, 0],
            &[1, 0, 1],
            &[1, 0xFF],
            &[0xFF],
            &[0xFF, 0],
            &[0xFF, 0xFF],
        ];
        let b = |v: &[u8]| IdbKey::Binary(v.to_vec());
        // The values are listed in key order.
        for pair in values.windows(2) {
            assert!(b(pair[0]) < b(pair[1]), "{pair:?}");
        }
        let mut keys = vec![
            IdbKey::Number(f64::INFINITY),
            IdbKey::Date(4.0),
            IdbKey::string("\u{FFFF}"),
            IdbKey::String(vec![0xD800]),
            IdbKey::String(vec![0xDFFF, 0, 0xD800]),
            IdbKey::Array(vec![]),
        ];
        for v in values {
            keys.push(b(v));
            keys.push(IdbKey::Array(vec![b(v)]));
            keys.push(IdbKey::Array(vec![b(v), IdbKey::Array(vec![])]));
            keys.push(IdbKey::Array(vec![b(v), IdbKey::Number(1.0)]));
            keys.push(IdbKey::Array(vec![b(v), b(&[])]));
            keys.push(IdbKey::Array(vec![b(v), b(&[0xFF])]));
            keys.push(IdbKey::Array(vec![IdbKey::Array(vec![b(v)]), b(&[0])]));
        }
        for x in &keys {
            assert_eq!(IdbKey::deserialize(&x.serialize()).as_ref(), Some(x));
            for y in &keys {
                assert_eq!(
                    x.serialize().cmp(&y.serialize()),
                    x.cmp(y),
                    "byte order mismatch: {x:?} and {y:?}"
                );
            }
        }
    }

    #[test]
    fn deserialize_trailing_bytes_rejected() {
        let key = IdbKey::Number(1.0);
        let mut bytes = key.serialize();
        bytes.push(0xFF);
        assert!(IdbKey::deserialize(&bytes).is_none());
    }

    #[test]
    fn deserialize_empty_rejected() {
        assert!(IdbKey::deserialize(&[]).is_none());
    }

    #[test]
    fn deserialize_unknown_tag_rejected() {
        assert!(IdbKey::deserialize(&[0x06, 0]).is_none());
        // A binary key without its terminator, or cut after the mark.
        for cut in [&[0x04][..], &[0x04, 1], &[0x04, 0, 0xFF]] {
            assert!(IdbKey::deserialize(cut).is_none(), "{cut:?}");
        }
    }

    #[test]
    fn serialize_roundtrip_unicode_string() {
        let key = IdbKey::string("\u{1F600}\u{00E9}\u{3042}");
        let bytes = key.serialize();
        let decoded = IdbKey::deserialize(&bytes).unwrap();
        assert_eq!(key, decoded);
    }
}
