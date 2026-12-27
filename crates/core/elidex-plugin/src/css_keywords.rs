//! Keyword membership shared by property grammars and CSSOM.

/// CSS Cascade 5 §7.3. Recognition is independent of cascade support.
#[must_use]
pub fn is_css_wide_keyword(ident: &str) -> bool {
    [
        "initial",
        "inherit",
        "unset",
        "revert",
        "revert-layer",
        "revert-rule",
    ]
    .iter()
    .any(|word| ident.eq_ignore_ascii_case(word))
}

/// CSS Values 4 §4.2. Individual grammars can reserve additional names.
#[must_use]
pub fn is_excluded_custom_ident(ident: &str) -> bool {
    is_css_wide_keyword(ident) || ident.eq_ignore_ascii_case("default")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn css_wide_and_custom_ident_sets() {
        for word in [
            "initial",
            "inherit",
            "unset",
            "revert",
            "revert-layer",
            "revert-rule",
        ] {
            assert!(is_css_wide_keyword(word));
            assert!(is_excluded_custom_ident(&word.to_ascii_uppercase()));
        }
        assert!(!is_css_wide_keyword("Default"));
        assert!(is_excluded_custom_ident("DeFaUlt"));
        for name in [
            "none",
            "span",
            "auto",
            "initially",
            "revert-rules",
            "İNITIAL",
        ] {
            assert!(!is_excluded_custom_ident(name));
        }
    }
}
