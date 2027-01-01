//! The name test of custom elements (HTML §4.13.3 "valid custom element name").

/// The names with a hyphen that HTML §4.13.3 excludes: elements of SVG 2 and
/// `MathML`.
const EXCLUDED_NAMES: [&str; 8] = [
    "annotation-xml",
    "color-profile",
    "font-face",
    "font-face-src",
    "font-face-uri",
    "font-face-format",
    "font-face-name",
    "missing-glyph",
];

/// Whether `name` is a valid custom element name (HTML §4.13.3): it is a valid
/// element local name (DOM §1.4), its first code point is an ASCII lower alpha,
/// it has no ASCII upper alpha, it contains a `-`, and it is not one of the
/// names that SVG 2 and `MathML` define with a `-`.
///
/// With an ASCII alpha first, a valid element local name is one without ASCII
/// whitespace, U+0000, `/` and `>`.
#[must_use]
pub fn is_valid_custom_element_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && !name.contains(|c: char| {
            c.is_ascii_whitespace() || c.is_ascii_uppercase() || matches!(c, '\0' | '/' | '>')
        })
        && name.contains('-')
        && !EXCLUDED_NAMES.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::{is_valid_custom_element_name, EXCLUDED_NAMES};

    #[test]
    fn names_that_meet_every_condition() {
        for name in [
            "my-element",
            "x-",
            "xml-a",
            "xmlns-a",
            "x-a\"b",
            "x-é",
            "math-α",
            "emotion-😍",
            "x-a:b=<'",
            // U+000B is not ASCII whitespace.
            "x-a\u{B}",
        ] {
            assert!(is_valid_custom_element_name(name), "{name:?}");
        }
    }

    #[test]
    fn not_a_valid_element_local_name() {
        for name in [
            "", "x-a b", "x-a\t", "x-a\n", "x-a\u{C}", "x-a\r", "x-a\0", "x-a/", "x-a>",
        ] {
            assert!(!is_valid_custom_element_name(name), "{name:?}");
        }
    }

    #[test]
    fn first_code_point_is_not_an_ascii_lower_alpha() {
        for name in ["A-x", "1-a", "-a", "é-a", ":-a", "_-a"] {
            assert!(!is_valid_custom_element_name(name), "{name:?}");
        }
    }

    #[test]
    fn has_an_ascii_upper_alpha() {
        for name in ["x-A", "xA-b"] {
            assert!(!is_valid_custom_element_name(name), "{name:?}");
        }
    }

    #[test]
    fn has_no_hyphen() {
        for name in ["div", "myelement", "x_a"] {
            assert!(!is_valid_custom_element_name(name), "{name:?}");
        }
    }

    #[test]
    fn excluded_names() {
        for name in EXCLUDED_NAMES {
            assert!(!is_valid_custom_element_name(name), "{name:?}");
        }
    }
}
