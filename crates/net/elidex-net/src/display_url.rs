//! The form of a URL that is shown to the user or written to a log or an error text.

/// `url` without its username and password, which can be mistaken for a host (URL
/// Standard §4.8.1 "Browsers should not render a URL's username and password") and
/// would put a password into the output. The document URL and the history entry keep
/// the full URL.
#[must_use]
pub fn display_url(url: &url::Url) -> url::Url {
    let mut shown = url.clone();
    strip_url_credentials(&mut shown);
    shown
}

/// Remove URL userinfo before logging or forwarding a URL without HTTP authentication.
pub fn strip_url_credentials(shown: &mut url::Url) {
    // Both setters fail only for a URL that cannot carry credentials, which then
    // has none to remove.
    let _ = shown.set_username("");
    let _ = shown.set_password(None);
}

#[cfg(test)]
mod tests {
    use super::display_url;

    fn shown(url: &str) -> String {
        display_url(&url::Url::parse(url).unwrap()).to_string()
    }

    #[test]
    fn removes_the_username_and_the_password_only() {
        assert_eq!(
            shown("https://user:pw@example.com:8080/p?q#f"),
            "https://example.com:8080/p?q#f"
        );
        assert_eq!(shown("https://user@example.com/"), "https://example.com/");
        assert_eq!(shown("https://example.com/"), "https://example.com/");
    }

    #[test]
    fn keeps_a_url_that_cannot_carry_credentials() {
        assert_eq!(shown("data:text/plain,a@b"), "data:text/plain,a@b");
        assert_eq!(shown("about:blank"), "about:blank");
    }
}
