//! CORS (Cross-Origin Resource Sharing) validation.
//!
//! Validates that responses include appropriate CORS headers when the
//! request is cross-origin.

mod classification;
pub use classification::{
    classify_reply, CorsClassification, CorsOutcome, FetchCorsMeta, ResponseType,
};

use crate::error::{NetError, NetErrorKind};

/// Fetch §2.2.2, get a header from a list. Field names are ASCII
/// case-insensitive. Parsed values retain their bytes and order.
#[must_use]
pub fn get_header<'a>(
    headers: &'a [(String, String)],
    name: &str,
) -> Option<std::borrow::Cow<'a, str>> {
    let mut values = headers
        .iter()
        .filter(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str());
    let mut result = std::borrow::Cow::Borrowed(values.next()?);
    for value in values {
        let combined = result.to_mut();
        combined.push_str(", ");
        combined.push_str(value);
    }
    Some(result)
}

fn allows_credentials(headers: &[(String, String)]) -> bool {
    get_header(headers, "access-control-allow-credentials").as_deref() == Some("true")
}

/// Fetch §4.10 CORS check. Pass the byte-serialized request origin
/// and whether the request's credentials mode is Include.
///
/// # Errors
///
/// Returns `CorsBlocked` for a missing or mismatched origin or when
/// the response fails the credentials check.
pub fn cors_check(
    origin: &str,
    headers: &[(String, String)],
    include: bool,
) -> Result<(), NetError> {
    // Steps 1–4. A missing field differs from the literal origin "null".
    let allowed = get_header(headers, "access-control-allow-origin").ok_or_else(|| {
        NetError::new(
            NetErrorKind::CorsBlocked,
            "CORS: missing Access-Control-Allow-Origin",
        )
    })?;
    if !include && allowed == "*" {
        return Ok(());
    }
    if allowed != origin {
        return Err(NetError::new(
            NetErrorKind::CorsBlocked,
            "CORS: Access-Control-Allow-Origin does not match the request origin",
        ));
    }
    // Steps 5–8. Only Include needs the exact byte sequence "true".
    if !include || allows_credentials(headers) {
        return Ok(());
    }
    Err(NetError::new(
        NetErrorKind::CorsBlocked,
        "CORS: Access-Control-Allow-Credentials: true required",
    ))
}

#[cfg(test)]
mod check_tests {
    use super::*;

    #[test]
    fn literal_null_is_distinct_from_a_missing_origin() {
        assert!(cors_check("null", &[], false).is_err());
        let fields = [("access-control-allow-origin".into(), "null".into())];
        assert!(cors_check("null", &fields, false).is_ok());
    }

    #[test]
    fn header_get_combines_values_in_order_without_trimming() {
        let fields = [
            ("Example".into(), "one ".into()),
            ("unrelated".into(), "other".into()),
            ("example".into(), "two".into()),
        ];
        assert_eq!(get_header(&fields, "EXAMPLE").as_deref(), Some("one , two"));
    }
}
