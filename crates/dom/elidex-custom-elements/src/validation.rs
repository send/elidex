//! The custom element names that the registry accepts today.

use elidex_ecs::is_valid_custom_element_name;

/// Whether `name` is a custom element name that `define`, `get`, `whenDefined`,
/// the registry and the state of a created element accept today: the names that
/// HTML §4.13.3 allows ([`is_valid_custom_element_name`]), of which only those
/// that do not start with `xml` and whose ASCII characters are lowercase
/// letters, digits, `-`, `_` and `.`, until
/// `#11-custom-element-name-acceptance-narrow`.
#[must_use]
pub fn is_accepted_custom_element_name(name: &str) -> bool {
    is_valid_custom_element_name(name)
        && !name.starts_with("xml")
        && name.chars().all(|c| {
            c.is_ascii_lowercase()
                || c.is_ascii_digit()
                || matches!(c, '-' | '_' | '.')
                || !c.is_ascii()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_names() {
        assert!(is_accepted_custom_element_name("my-element"));
        assert!(is_accepted_custom_element_name("x-foo"));
        assert!(is_accepted_custom_element_name("app-header"));
        assert!(is_accepted_custom_element_name("my-component.v2"));
        assert!(is_accepted_custom_element_name("my_custom-element"));
    }

    #[test]
    fn invalid_names() {
        assert!(!is_accepted_custom_element_name("")); // empty
        assert!(!is_accepted_custom_element_name("div")); // no hyphen
        assert!(!is_accepted_custom_element_name("MyElement")); // uppercase start
        assert!(!is_accepted_custom_element_name("1-element")); // digit start
        assert!(!is_accepted_custom_element_name("-element")); // hyphen start
        assert!(!is_accepted_custom_element_name("font-face")); // reserved
        assert!(!is_accepted_custom_element_name("annotation-xml")); // reserved
        assert!(!is_accepted_custom_element_name("xml-button")); // xml prefix not accepted today
        assert!(!is_accepted_custom_element_name("xmlns-foo")); // xml prefix not accepted today
    }
}
