//! HTML integer microsyntax shared by content attributes and IDL reflection.

/// HTML §2.3.4.1 integer parsing, saturating at the storage bounds.
/// Every consuming attribute has bounds narrower than i128.
#[must_use]
pub fn parse_html_integer(raw: &str) -> Option<i128> {
    let input = raw.trim_ascii_start();
    let unsigned = input.strip_prefix(['+', '-']).unwrap_or(input);
    let end = unsigned
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(unsigned.len());
    if end == 0 {
        return None;
    }
    let signed_digits = &input[..input.len() - unsigned.len() + end];
    let bound = if input.starts_with('-') {
        i128::MIN
    } else {
        i128::MAX
    };
    Some(signed_digits.parse::<i128>().unwrap_or(bound))
}

/// HTML §2.3.4.2 accepts zero (including signed zero) and positive values.
#[must_use]
pub fn parse_html_nonnegative_integer(raw: &str) -> Option<u128> {
    u128::try_from(parse_html_integer(raw)?).ok()
}

/// Non-negative integer stored in a u32, saturating overflow.
#[must_use]
pub fn parse_html_u32(raw: &str) -> Option<u32> {
    parse_html_nonnegative_integer(raw).map(|n| u32::try_from(n).unwrap_or(u32::MAX))
}
