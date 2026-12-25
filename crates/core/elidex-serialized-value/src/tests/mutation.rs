//! Damaged bytes: refused, or a record that encodes to the same bytes.

use super::corpus::{corpus, each_mutated, generated};
use super::*;

fn valid_inputs() -> impl Iterator<Item = Vec<u8>> {
    corpus().into_iter().chain((0..64).map(generated))
}

#[test]
fn valid_inputs_encode_to_the_same_bytes() {
    for bytes in valid_inputs() {
        let record = SerializedValue::decode(&bytes).unwrap();
        assert_eq!(record.encode(), bytes);
    }
}

#[test]
fn every_prefix_is_truncated() {
    for bytes in valid_inputs() {
        for end in 0..bytes.len() {
            assert_eq!(
                SerializedValue::decode(&bytes[..end]).err(),
                Some(DecodeError::Truncated),
                "{end} of {bytes:?}"
            );
        }
    }
}

#[test]
fn mutated_bytes_are_refused_or_canonical() {
    let (mut accepted, mut refused) = (0_u32, 0_u32);
    each_mutated(|bytes| match SerializedValue::decode(bytes) {
        Ok(record) => {
            accepted += 1;
            assert_eq!(record.encode(), bytes);
        }
        Err(_) => refused += 1,
    });
    // Both outcomes occur, so both halves of the property were tried.
    assert!(accepted > 1000 && refused > 1000, "{accepted} {refused}");
}
