//! Fetch §3.4, extracting a length from a header list.

/// A conflicting field list or a decimal length outside the progress counter's range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LengthError {
    ConflictingValues,
    Overflow,
}

/// Fetch §3.4 #header-list-extract-a-length. Use the exposed field list,
/// independent of the number of bytes available from the body reader.
///
/// # Errors
/// Different field values fail before decimal conversion. An unrepresentable
/// length also fails so a caller never reports a wrapped progress total.
pub fn extract_length(headers: &[(String, String)]) -> Result<Option<u64>, LengthError> {
    let mut fields = headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .map(|(_, value)| value.as_str());
    let Some(first) = fields.next() else {
        return Ok(None);
    };
    // Fetch §2.2.2 gets a combined value before splitting quoted strings.
    let combined;
    let value = if let Some(second) = fields.next() {
        let bytes = crate::combine_header_values(
            [first, second].into_iter().chain(fields).map(str::as_bytes),
        )
        .expect("two fields");
        combined = String::from_utf8(bytes).expect("UTF-8 values joined with ASCII");
        combined.as_str()
    } else {
        first
    };
    let mut values = crate::split_header_value(value);
    let candidate = values.next().unwrap_or_default();
    if values.any(|item| item != candidate) {
        return Err(LengthError::ConflictingValues);
    }
    if candidate.is_empty() || !candidate.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(None);
    }
    candidate
        .parse()
        .map(Some)
        .map_err(|_| LengthError::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicates_must_match_before_parsing() {
        let field = |value: &str| ("Content-Length".to_owned(), value.to_owned());
        assert_eq!(
            extract_length(&[field(" 7, 7\t"), ("CONTENT-LENGTH".into(), "7".into())]),
            Ok(Some(7))
        );
        for value in ["7, 07", "7,", "bad, 7"] {
            assert_eq!(
                extract_length(&[field(value)]),
                Err(LengthError::ConflictingValues)
            );
        }
        assert_eq!(
            extract_length(&[field("7"), field("8")]),
            Err(LengthError::ConflictingValues)
        );
        assert_eq!(extract_length(&[field("\"7"), field("7\"")]), Ok(None));
    }

    #[test]
    fn decimal_or_unknown() {
        assert_eq!(extract_length(&[]), Ok(None));
        let length = |value: &str| extract_length(&[("content-length".into(), value.into())]);
        for value in ["", " ", "+7", "-1", "７", "7.0"] {
            assert_eq!(length(value), Ok(None));
        }
        assert_eq!(length("00"), Ok(Some(0)));
        assert_eq!(length("18446744073709551615"), Ok(Some(u64::MAX)));
        assert_eq!(length("18446744073709551616"), Err(LengthError::Overflow));
    }
}
