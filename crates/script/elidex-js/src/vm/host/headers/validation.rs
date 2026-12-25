//! Header name / value validation + normalisation primitives
//! (WHATWG Fetch §5.2 + RFC 7230).
//!
//! Pure functions over `VmInner` string pool handles — no Headers
//! state is touched, so this module has no dependency on the
//! surrounding `Headers` object machinery.  Split out of
//! `headers.rs` to keep that file under the project's 1000-line
//! convention (Copilot R23.1).

#![cfg(feature = "engine")]

use super::super::super::value::{StringId, VmError};
use super::super::super::VmInner;

/// RFC 7230 ABNF `tchar` — the permitted bytes in a header field
/// name.  Used by [`is_valid_header_name`]; any other byte
/// (including non-ASCII, CR, LF, NUL, whitespace, or the delimiter
/// characters) disqualifies the name.
#[inline]
fn is_tchar(b: u8) -> bool {
    matches!(
        b,
        b'!' | b'#'
            | b'$'
            | b'%'
            | b'&'
            | b'\''
            | b'*'
            | b'+'
            | b'-'
            | b'.'
            | b'^'
            | b'_'
            | b'`'
            | b'|'
            | b'~'
            | b'0'..=b'9'
            | b'A'..=b'Z'
            | b'a'..=b'z'
    )
}

fn is_valid_header_name(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(is_tchar)
}

/// Fetch §2.2.2, header value. Check the bytes left after normalization.
fn is_valid_header_value_content(s: &str) -> bool {
    !s.bytes().any(|b| matches!(b, 0x00 | 0x0A | 0x0D))
}

/// Fetch §2.2.2 #concept-header-value-normalize and #http-whitespace-byte.
/// Only the leading and trailing runs of HTTP whitespace are removed.
fn trim_http_whitespace(s: &str) -> &str {
    s.trim_matches(['\t', ' ', '\r', '\n'])
}

/// Fetch §5.1, append a header and Headers.set, steps 1–2. Normalize the
/// value before validation. Broker responses share this conversion.
pub(in crate::vm::host) fn validate_and_normalise(
    vm: &mut VmInner,
    name_sid: StringId,
    value_sid: StringId,
    error_prefix: &str,
) -> Result<(StringId, StringId), VmError> {
    let name_sid = validate_and_normalise_name(vm, name_sid, error_prefix)?;
    let value_raw = vm.strings.get_utf8(value_sid);
    let trimmed = trim_http_whitespace(&value_raw);
    if !is_valid_header_value_content(trimmed) {
        return Err(VmError::type_error(format!(
            "{error_prefix}: Invalid header value — contains CR, LF, or NUL"
        )));
    }
    // Re-intern the trimmed form only if trimming changed bytes —
    // otherwise keep the original StringId so repeated adds share
    // pool entries.
    let value_sid = if trimmed.len() == value_raw.len() {
        value_sid
    } else {
        vm.strings.intern(trimmed)
    };
    Ok((name_sid, value_sid))
}

/// `pub(super)` so `Headers.prototype.{get,has,delete}` can reuse
/// the name-only validation path for their single-name argument
/// (§5.2 validation covers both name and value, but those methods
/// only operate on the name).
pub(super) fn validate_and_normalise_name(
    vm: &mut VmInner,
    name_sid: StringId,
    error_prefix: &str,
) -> Result<StringId, VmError> {
    let raw = vm.strings.get_utf8(name_sid);
    if !is_valid_header_name(&raw) {
        return Err(VmError::type_error(format!(
            "{error_prefix}: Invalid header name '{raw}' — must match RFC 7230 token syntax"
        )));
    }
    let lower = raw.to_ascii_lowercase();
    // Avoid the re-intern if already lowercase (common case for
    // wire-format names like `content-type`).
    let name_sid = if lower == raw {
        name_sid
    } else {
        vm.strings.intern(&lower)
    };
    Ok(name_sid)
}
