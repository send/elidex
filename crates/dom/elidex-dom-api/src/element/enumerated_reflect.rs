//! HTML §"reflect" enumerated-attribute canonical-value mapping
//! (slot `#11-tags-T2a-url-bearing`).
//!
//! HTML §2.3.3 defines how keywords and defaults determine an enumerated
//! attribute's state. For IDL reflection limited to known values, §2.6.1
//! defines how the getter uses the state's canonical keyword.
//!
//! This module hosts the shared canonicalisation routine plus the
//! per-IDL-attribute tables consumed by HTMLImageElement /
//! HTMLAnchorElement / HTMLAreaElement / HTMLScriptElement /
//! HTMLLinkElement getters in the T2a slot, and by `<area>.shape`.
//!
//! ## Layering
//!
//! Engine-independent.  Tables (`*_VALUES`, `*_MISSING_DEFAULT`,
//! `*_INVALID_DEFAULT` consts) and the canonicalisation algorithm
//! ([`canonicalize_enumerated_attr`]) live here; VM `host/` consumes
//! them through getter helpers (`get_enumerated_reflect` /
//! `get_enumerated_reflect_nullable` in
//! `vm/host/html_hyperlink_mixin.rs`) and **does not** route through
//! a dom-api registry handler — the algorithm is pure data + a `match`
//! against the keyword table, so the binding inlines the call rather
//! than going through `invoke_dom_api`.  Per CLAUDE.md "Layering
//! mandate" the algorithm itself stays in this engine-independent
//! crate.

/// Canonicalise an enumerated-attribute raw value against a known keyword
/// table.  Performs ASCII case-insensitive match per HTML §2.3.3.
///
/// - `raw = None` → returns `missing_default`
/// - `raw = Some(value)` matching any `known` (ASCII-CI) → returns
///   the canonical keyword
/// - otherwise → returns `invalid_default`
///
/// All defaults and keywords are `&'static str` so the cost is a
/// pointer copy except for the borrowed return.
pub fn canonicalize_enumerated_attr(
    raw: Option<&str>,
    known: &[&'static str],
    missing_default: &'static str,
    invalid_default: &'static str,
) -> &'static str {
    let Some(value) = raw else {
        return missing_default;
    };
    for &candidate in known {
        if value.eq_ignore_ascii_case(candidate) {
            return candidate;
        }
    }
    invalid_default
}

// ---------------------------------------------------------------------------
// Canonical-value tables (HTML §"reflect" enumerated-attribute set)
// ---------------------------------------------------------------------------

/// HTML §4.10.19.6 method keywords and invalid-value default.
pub const FORM_METHOD_DEFAULT: &str = "get";
pub const FORM_METHOD_VALUES: &[&str] = &[FORM_METHOD_DEFAULT, "post", "dialog"];

/// HTML §4.10.19.6 encoding keywords and invalid-value default.
pub const FORM_ENCTYPE_DEFAULT: &str = "application/x-www-form-urlencoded";
pub const FORM_ENCTYPE_VALUES: &[&str] =
    &[FORM_ENCTYPE_DEFAULT, "multipart/form-data", "text/plain"];

/// HTML §2.6.1 DOMString getter steps 4.1–4.2 for `formMethod`.
/// A missing override has no state and reflects as the empty string.
pub fn reflect_form_method_override(raw: Option<&str>) -> &'static str {
    canonicalize_enumerated_attr(raw, FORM_METHOD_VALUES, "", FORM_METHOD_DEFAULT)
}

/// HTML §2.6.1 DOMString getter steps 4.1–4.2 for `formEnctype`.
/// A missing override has no state and reflects as the empty string.
pub fn reflect_form_enctype_override(raw: Option<&str>) -> &'static str {
    canonicalize_enumerated_attr(raw, FORM_ENCTYPE_VALUES, "", FORM_ENCTYPE_DEFAULT)
}

/// `referrerPolicy` IDL attribute (HTML §2.5.5 referrer policy).
///
/// Missing default = `""` (empty), invalid default = `""` (empty).
/// Used by HTMLAnchorElement / HTMLAreaElement / HTMLImageElement /
/// HTMLScriptElement / HTMLLinkElement / HTMLIFrameElement.
pub const REFERRER_POLICY_VALUES: &[&str] = &[
    "",
    "no-referrer",
    "no-referrer-when-downgrade",
    "origin",
    "origin-when-cross-origin",
    "same-origin",
    "strict-origin",
    "strict-origin-when-cross-origin",
    "unsafe-url",
];
pub const REFERRER_POLICY_MISSING_DEFAULT: &str = "";
pub const REFERRER_POLICY_INVALID_DEFAULT: &str = "";

/// `crossOrigin` IDL attribute (HTML §2.5.4 CORS settings).
///
/// IDL type `DOMString?` (nullable).  The prototype-side binding
/// goes through `get_enumerated_reflect_nullable` (in
/// `vm/host/html_hyperlink_mixin.rs`) which returns `JsValue::Null`
/// directly when the content attribute is absent, so
/// `CROSS_ORIGIN_MISSING_DEFAULT` is **not consumed by the binding**;
/// it is retained only for the engine-independent canonicalisation
/// table machinery + the unit tests in this module.  Invalid default
/// = `"anonymous"` per HTML.
pub const CROSS_ORIGIN_VALUES: &[&str] = &["", "anonymous", "use-credentials"];
pub const CROSS_ORIGIN_MISSING_DEFAULT: &str = "";
pub const CROSS_ORIGIN_INVALID_DEFAULT: &str = "anonymous";

/// `loading` IDL attribute (HTML §2.5.7 lazy loading).
///
/// Missing default = `"eager"`, invalid default = `"eager"`.
pub const LOADING_VALUES: &[&str] = &["eager", "lazy"];
pub const LOADING_MISSING_DEFAULT: &str = "eager";
pub const LOADING_INVALID_DEFAULT: &str = "eager";

/// HTML §4.8.3 defines img.decoding. Section 4.8.4.3.4 defines its hint keywords.
///
/// Missing default = `"auto"`, invalid default = `"auto"`.
pub const DECODING_VALUES: &[&str] = &["sync", "async", "auto"];
pub const DECODING_MISSING_DEFAULT: &str = "auto";
pub const DECODING_INVALID_DEFAULT: &str = "auto";

/// HTML §2.5.9 defines the `fetchpriority` content attribute. HTMLImageElement
/// exposes it as `fetchPriority` (HTML §4.8.3).
///
/// Missing default = `"auto"`, invalid default = `"auto"`.
pub const FETCH_PRIORITY_VALUES: &[&str] = &["high", "low", "auto"];
pub const FETCH_PRIORITY_MISSING_DEFAULT: &str = "auto";
pub const FETCH_PRIORITY_INVALID_DEFAULT: &str = "auto";

/// HTML §4.8.13 uses the rectangle state for a missing or invalid shape content
/// attribute. The VM also applies this table to the IDL getter, which the spec
/// declares as an ordinary reflected DOMString.
pub const AREA_SHAPE_VALUES: &[&str] = &["circle", "default", "poly", "rect"];
pub const AREA_SHAPE_MISSING_DEFAULT: &str = "rect";
pub const AREA_SHAPE_INVALID_DEFAULT: &str = "rect";

/// `<th>.scope` / `<td>.scope` IDL attribute (HTML §4.9.10 table
/// cell scope).  Per spec the IDL is on the shared
/// HTMLTableCellElement interface so both `<th>` and `<td>` accept
/// the accessor; only `<th>.scope` carries semantic weight (header
/// cell association).  ASCII-CI canonicalisation per §2.3.3.
///
/// Missing default = `""`, invalid default = `""`.
pub const SCOPE_VALUES: &[&str] = &["row", "col", "rowgroup", "colgroup"];
pub const SCOPE_MISSING_DEFAULT: &str = "";
pub const SCOPE_INVALID_DEFAULT: &str = "";

// ---------------------------------------------------------------------------
// Case-sensitive marker lookup used by the current ol.type getter
// ---------------------------------------------------------------------------

/// Return an exact match from the supplied table, or the empty string. The
/// current ol.type binding uses this helper to distinguish uppercase and lowercase
/// marker types and discards unrecognized attribute values.
pub fn canonicalize_limited_to_known_values(
    raw: Option<&str>,
    known: &[&'static str],
) -> &'static str {
    let Some(value) = raw else {
        return "";
    };
    for &candidate in known {
        if value == candidate {
            return candidate;
        }
    }
    ""
}

/// Marker types recognized by the implementation. HTML §4.4.5 defines the
/// marker meanings and declares ol.type as an ordinary reflected DOMString.
pub const OL_TYPE_VALUES: &[&str] = &["1", "a", "A", "i", "I"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn present_empty_submission_overrides_reflect_invalid_defaults() {
        assert_eq!(reflect_form_method_override(Some("")), "get");
        assert_eq!(
            reflect_form_enctype_override(Some("")),
            "application/x-www-form-urlencoded"
        );
    }

    #[test]
    fn referrer_policy_canonicalises_match() {
        assert_eq!(
            canonicalize_enumerated_attr(
                Some("origin"),
                REFERRER_POLICY_VALUES,
                REFERRER_POLICY_MISSING_DEFAULT,
                REFERRER_POLICY_INVALID_DEFAULT
            ),
            "origin"
        );
    }

    #[test]
    fn referrer_policy_ascii_ci_match() {
        assert_eq!(
            canonicalize_enumerated_attr(
                Some("ORIGIN"),
                REFERRER_POLICY_VALUES,
                REFERRER_POLICY_MISSING_DEFAULT,
                REFERRER_POLICY_INVALID_DEFAULT
            ),
            "origin"
        );
    }

    #[test]
    fn referrer_policy_invalid_returns_default() {
        assert_eq!(
            canonicalize_enumerated_attr(
                Some("bogus"),
                REFERRER_POLICY_VALUES,
                REFERRER_POLICY_MISSING_DEFAULT,
                REFERRER_POLICY_INVALID_DEFAULT
            ),
            ""
        );
    }

    #[test]
    fn referrer_policy_missing_returns_default() {
        assert_eq!(
            canonicalize_enumerated_attr(
                None,
                REFERRER_POLICY_VALUES,
                REFERRER_POLICY_MISSING_DEFAULT,
                REFERRER_POLICY_INVALID_DEFAULT
            ),
            ""
        );
    }

    #[test]
    fn area_shape_invalid_default_rect() {
        assert_eq!(
            canonicalize_enumerated_attr(
                Some("triangle"),
                AREA_SHAPE_VALUES,
                AREA_SHAPE_MISSING_DEFAULT,
                AREA_SHAPE_INVALID_DEFAULT
            ),
            "rect"
        );
    }

    #[test]
    fn area_shape_missing_default_rect() {
        assert_eq!(
            canonicalize_enumerated_attr(
                None,
                AREA_SHAPE_VALUES,
                AREA_SHAPE_MISSING_DEFAULT,
                AREA_SHAPE_INVALID_DEFAULT
            ),
            "rect"
        );
    }

    #[test]
    fn area_shape_canonicalises() {
        assert_eq!(
            canonicalize_enumerated_attr(
                Some("CIRCLE"),
                AREA_SHAPE_VALUES,
                AREA_SHAPE_MISSING_DEFAULT,
                AREA_SHAPE_INVALID_DEFAULT
            ),
            "circle"
        );
    }

    #[test]
    fn loading_invalid_default_eager() {
        assert_eq!(
            canonicalize_enumerated_attr(
                Some("bogus"),
                LOADING_VALUES,
                LOADING_MISSING_DEFAULT,
                LOADING_INVALID_DEFAULT
            ),
            "eager"
        );
    }

    #[test]
    fn cross_origin_invalid_default_anonymous() {
        assert_eq!(
            canonicalize_enumerated_attr(
                Some("bogus"),
                CROSS_ORIGIN_VALUES,
                CROSS_ORIGIN_MISSING_DEFAULT,
                CROSS_ORIGIN_INVALID_DEFAULT
            ),
            "anonymous"
        );
    }

    #[test]
    fn cross_origin_missing_default_empty() {
        assert_eq!(
            canonicalize_enumerated_attr(
                None,
                CROSS_ORIGIN_VALUES,
                CROSS_ORIGIN_MISSING_DEFAULT,
                CROSS_ORIGIN_INVALID_DEFAULT
            ),
            ""
        );
    }

    #[test]
    fn fetch_priority_canonicalises() {
        assert_eq!(
            canonicalize_enumerated_attr(
                Some("HIGH"),
                FETCH_PRIORITY_VALUES,
                FETCH_PRIORITY_MISSING_DEFAULT,
                FETCH_PRIORITY_INVALID_DEFAULT
            ),
            "high"
        );
    }

    #[test]
    fn decoding_missing_default_auto() {
        assert_eq!(
            canonicalize_enumerated_attr(
                None,
                DECODING_VALUES,
                DECODING_MISSING_DEFAULT,
                DECODING_INVALID_DEFAULT
            ),
            "auto"
        );
    }

    // -- canonicalize_limited_to_known_values (case-sensitive) --------------

    #[test]
    fn ol_type_distinct_lowercase_uppercase() {
        assert_eq!(
            canonicalize_limited_to_known_values(Some("a"), OL_TYPE_VALUES),
            "a"
        );
        assert_eq!(
            canonicalize_limited_to_known_values(Some("A"), OL_TYPE_VALUES),
            "A"
        );
        assert_eq!(
            canonicalize_limited_to_known_values(Some("i"), OL_TYPE_VALUES),
            "i"
        );
        assert_eq!(
            canonicalize_limited_to_known_values(Some("I"), OL_TYPE_VALUES),
            "I"
        );
        assert_eq!(
            canonicalize_limited_to_known_values(Some("1"), OL_TYPE_VALUES),
            "1"
        );
    }

    #[test]
    fn ol_type_invalid_returns_empty() {
        assert_eq!(
            canonicalize_limited_to_known_values(Some("X"), OL_TYPE_VALUES),
            ""
        );
        assert_eq!(
            canonicalize_limited_to_known_values(Some(""), OL_TYPE_VALUES),
            ""
        );
    }

    #[test]
    fn ol_type_missing_returns_empty() {
        assert_eq!(
            canonicalize_limited_to_known_values(None, OL_TYPE_VALUES),
            ""
        );
    }

    #[test]
    fn ol_type_case_sensitive_no_collapse() {
        // "B" doesn't match "a"/"A"/"1"/"i"/"I" — the case-insensitive
        // canonicalize_enumerated_attr would treat "A" as matching "a"
        // (collapsing the two), but the limited-to-known-values variant
        // must keep them distinct.
        assert_eq!(
            canonicalize_limited_to_known_values(Some("B"), OL_TYPE_VALUES),
            ""
        );
    }
}
