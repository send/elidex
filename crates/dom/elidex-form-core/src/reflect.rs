//! Content-attribute reflection/parse helpers (pattern regex, positive-with-fallback integer reflection), split out to keep `lib.rs` under the 1000-line cap.

use std::sync::Arc;

/// Maximum pattern length to prevent `ReDoS` via excessively long regex patterns.
pub const MAX_PATTERN_LENGTH: usize = 1024;

/// Compile a `pattern` attribute value into an anchored regex.
///
/// Returns `None` if the pattern exceeds [`MAX_PATTERN_LENGTH`] or is not valid regex.
/// Per HTML spec §4.10.5.3.8, invalid patterns are silently ignored.
pub(crate) fn compile_pattern_regex(p: &str) -> Option<Arc<regex::Regex>> {
    if p.len() > MAX_PATTERN_LENGTH {
        return None;
    }
    let anchored = format!("^(?:{p})$");
    regex::RegexBuilder::new(&anchored)
        .size_limit(1 << 20)
        // JS pattern attribute uses the `u` flag (WHATWG HTML §4.10.5.3.8).
        // Rust regex defaults match this: \d/\w are ASCII-only, `.` matches Unicode scalars.
        .build()
        .ok()
        .map(Arc::new)
}

/// HTML §2.3.4.2 rules for parsing non-negative integers. Saturate large
/// magnitudes so every representable string length can be compared with them.
#[must_use]
pub fn parse_nonnegative_integer(value: Option<&str>) -> Option<usize> {
    let input = value?.trim_ascii_start();
    let unsigned = input.strip_prefix(['+', '-']).unwrap_or(input);
    let end = unsigned
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(unsigned.len());
    let digits = &unsigned[..end];
    if digits.is_empty() {
        return None;
    }
    let magnitude = digits.parse::<usize>().unwrap_or(usize::MAX);
    if input.starts_with('-') && magnitude != 0 {
        return None;
    }
    Some(magnitude)
}

/// HTML §2.6.1 getter for reflected non-negative integers through 2147483647.
#[must_use]
pub fn reflected_nonnegative(value: Option<&str>, default: i32) -> i32 {
    parse_nonnegative_integer(value)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(default)
}

/// Shared HTML §2.6.1 getter for input size (limited to only positive
/// numbers, default 20) and textarea rows/cols (positive with fallback).
#[must_use]
pub fn parse_positive_with_fallback(value: Option<&str>, default: u32) -> u32 {
    parse_nonnegative_integer(value)
        .and_then(|n| u32::try_from(n).ok())
        .filter(|&n| (1..=2_147_483_647).contains(&n))
        .unwrap_or(default)
}

/// HTML §4.10.7 select display size. An unparseable or absent size uses the
/// multiple-dependent default. A parsed zero is an explicit size.
#[must_use]
pub fn select_display_size(value: Option<&str>, multiple: bool) -> u32 {
    parse_nonnegative_integer(value).map_or(if multiple { 4 } else { 1 }, |n| {
        u32::try_from(n).unwrap_or(u32::MAX)
    })
}
