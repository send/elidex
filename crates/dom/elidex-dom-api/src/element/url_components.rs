//! Getters and setters of the URL components, as the APIs of the URL Standard
//! define them (URL §6.1 "URL class"). The hyperlink elements (HTML §4.6.3),
//! the `URL` interface and `Location` ([`crate::location_url`]) use this one set.
//!
//! The parsing is done by [`url::quirks`]. Each setter here gives it an input for
//! which its result is the one of the *basic URL parser* (URL §4.4) with a state
//! override, and handles the inputs for which it is not. Two differences come from
//! the representation of [`Url`] itself and stay:
//!
//! - a `file` path is normalized also when only the scheme changes to `file`: empty
//!   segments at its start are dropped, and a drive letter's `|` becomes `:`;
//! - spaces at the end of an opaque path are dropped when the query and the
//!   fragment become null.
//!
//! The setters that return `bool` return `false` when their steps end before the
//! parse, because the URL cannot have the component. A parse that fails is not
//! that case: the caller's next steps still run.

use url::{quirks, Position, Url};

/// `protocol` getter: the scheme, followed by `:`.
#[must_use]
pub fn protocol(url: &Url) -> String {
    quirks::protocol(url).to_owned()
}

/// `username` getter.
#[must_use]
pub fn username(url: &Url) -> String {
    quirks::username(url).to_owned()
}

/// `password` getter.
#[must_use]
pub fn password(url: &Url) -> String {
    quirks::password(url).to_owned()
}

/// `host` getter: the host and, when it is non-null, the port.
#[must_use]
pub fn host(url: &Url) -> String {
    quirks::host(url).to_owned()
}

/// `hostname` getter.
#[must_use]
pub fn hostname(url: &Url) -> String {
    quirks::hostname(url).to_owned()
}

/// `port` getter: empty for a null port, which is also the scheme's default port.
#[must_use]
pub fn port(url: &Url) -> String {
    quirks::port(url).to_owned()
}

/// `pathname` getter.
#[must_use]
pub fn pathname(url: &Url) -> String {
    quirks::pathname(url).to_owned()
}

/// `search` getter: empty for a null and for an empty query.
#[must_use]
pub fn search(url: &Url) -> String {
    quirks::search(url).to_owned()
}

/// `hash` getter: empty for a null and for an empty fragment.
#[must_use]
pub fn hash(url: &Url) -> String {
    quirks::hash(url).to_owned()
}

/// `origin` getter: the serialization of the origin (HTML §7.1.1).
#[must_use]
pub fn origin(url: &Url) -> String {
    quirks::origin(url)
}

/// The value given to [`set_protocol`] is not a scheme: the *scheme start state* or
/// the *scheme state* returned failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidScheme;

/// `protocol` setter: parse `value` followed by `:` with *scheme start state* as
/// state override. A valid scheme that the URL cannot change to leaves the URL as
/// it is and is not a failure (*scheme state* step 2.1).
pub fn set_protocol(url: &mut Url, value: &str) -> Result<(), InvalidScheme> {
    let mut scheme = without_tab_or_newline(value);
    scheme.truncate(scheme.find(':').unwrap_or(scheme.len()));
    scheme.make_ascii_lowercase();
    if !scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        || !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return Err(InvalidScheme);
    }
    // Scheme state step 2.1.4.
    if url.scheme() == "file" && has_no_host(url) {
        return Ok(());
    }
    if scheme == "file" && is_special(url) {
        // Scheme state step 2.1.3. `quirks` refuses every URL that has an
        // authority; parse the URL with the new scheme instead.
        if !includes_credentials(url) && url.port().is_none() {
            if let Ok(mut parsed) = Url::parse(&format!("file{}", &url[Position::AfterScheme..])) {
                // The setter changes only the scheme, and the parser drops a
                // `localhost` host.
                if parsed.host_str() != url.host_str() {
                    let _ = parsed.set_host(url.host_str());
                }
                *url = parsed;
            }
        }
        return Ok(());
    }
    let _ = quirks::set_protocol(url, &scheme);
    Ok(())
}

/// `username` setter.
pub fn set_username(url: &mut Url, value: &str) -> bool {
    !cannot_have_username_password_port(url) && quirks::set_username(url, value).is_ok()
}

/// `password` setter.
pub fn set_password(url: &mut Url, value: &str) -> bool {
    !cannot_have_username_password_port(url) && quirks::set_password(url, value).is_ok()
}

/// `host` setter: parse `value` with *host state* as state override. The host
/// changes also when the port after it is missing or invalid; the port is then
/// unchanged.
pub fn set_host(url: &mut Url, value: &str) -> bool {
    set_host_with(url, value, quirks::set_host)
}

/// `hostname` setter: parse `value` with *hostname state* as state override. A
/// value that has a port is a failure.
pub fn set_hostname(url: &mut Url, value: &str) -> bool {
    set_host_with(url, value, quirks::set_hostname)
}

fn set_host_with(url: &mut Url, value: &str, set: fn(&mut Url, &str) -> Result<(), ()>) -> bool {
    if url.cannot_be_a_base() {
        return false;
    }
    let special = is_special(url);
    let mut input = without_tab_or_newline(value);
    // The code points that end the host state, the file host state and the port
    // state.
    let end = input.find(|c| matches!(c, '/' | '?' | '#') || (special && c == '\\'));
    input.truncate(end.unwrap_or(input.len()));

    let failure = if url.scheme() == "file" {
        // With a state override, the file host state parses a drive letter as a
        // host, and neither `:` nor `|` can be in one.
        is_windows_drive_letter(&input)
    } else {
        // Host state steps 2.1, 3.1 and 3.2.
        input.starts_with(':')
            || (input.is_empty() && (special || includes_credentials(url) || url.port().is_some()))
    };
    if failure {
        return true;
    }
    let path_has_prefix = needs_path_prefix(url);
    if set(url, &input).is_ok() && path_has_prefix {
        // The host that was set is an authority.
        reserialize(url, true);
    }
    true
}

/// `port` setter: an empty `value` sets the port to null; otherwise parse it with
/// *port state* as state override, which reads the digits at its start.
pub fn set_port(url: &mut Url, value: &str) -> bool {
    if cannot_have_username_password_port(url) {
        return false;
    }
    // A value of only tabs and newlines is not the empty string, and has no digit:
    // port state step 2.2 returns failure.
    if value.is_empty() || !without_tab_or_newline(value).is_empty() {
        let _ = quirks::set_port(url, value);
    }
    true
}

/// `pathname` setter: empty the path, then parse `value` with *path start state* as
/// state override.
pub fn set_pathname(url: &mut Url, value: &str) -> bool {
    if url.cannot_be_a_base() {
        return false;
    }
    let input = without_tab_or_newline(value);
    let has_authority = url.has_authority();
    if input.is_empty() && !is_special(url) && has_authority {
        // Path start state step 5 adds a segment only when the host is null, and
        // `quirks` does it for an empty host too.
        url.set_path("");
    } else {
        quirks::set_pathname(url, &input);
    }
    if !has_authority && !is_special(url) {
        reserialize(url, false);
    }
    true
}

/// `search` setter: an empty `value` sets the query to null; otherwise parse it,
/// without one leading `?`, into an empty query.
pub fn set_search(url: &mut Url, value: &str) {
    quirks::set_search(url, value);
}

/// `hash` setter: an empty `value` sets the fragment to null; otherwise parse it,
/// without one leading `#`, into an empty fragment.
pub fn set_hash(url: &mut Url, value: &str) {
    quirks::set_hash(url, value);
}

/// *cannot have a username/password/port* (URL §4.1).
fn cannot_have_username_password_port(url: &Url) -> bool {
    has_no_host(url) || url.scheme() == "file"
}

/// The host is null or the empty string.
fn has_no_host(url: &Url) -> bool {
    url.host_str().is_none_or(str::is_empty)
}

fn includes_credentials(url: &Url) -> bool {
    !url.username().is_empty() || url.password().is_some_and(|p| !p.is_empty())
}

fn is_special(url: &Url) -> bool {
    matches!(
        url.scheme(),
        "ftp" | "file" | "http" | "https" | "ws" | "wss"
    )
}

fn is_windows_drive_letter(input: &str) -> bool {
    matches!(input.as_bytes(), [letter, b':' | b'|'] if letter.is_ascii_alphabetic())
}

/// *Basic URL parser* step 3.
fn without_tab_or_newline(value: &str) -> String {
    value.replace(['\t', '\n', '\r'], "")
}

/// Whether the *URL serializer* (URL §4.5) writes `/.` before the path, which would
/// otherwise read as an authority (step 4).
fn needs_path_prefix(url: &Url) -> bool {
    !url.has_authority() && url.path().starts_with("//")
}

/// Serialize `url` from its components and parse the result. The setters of the
/// `url` crate neither add nor remove the `/.` of [`needs_path_prefix`]. `url` has
/// no credentials. `has_authority` comes from the caller: after such a setter the
/// path can read as an authority.
fn reserialize(url: &mut Url, has_authority: bool) {
    let mut out = format!("{}:", url.scheme());
    if has_authority {
        out.push_str("//");
        out.push_str(quirks::host(url));
    } else if url.path().starts_with("//") {
        out.push_str("/.");
    }
    out.push_str(url.path());
    if let Some(query) = url.query() {
        out.push('?');
        out.push_str(query);
    }
    if let Some(fragment) = url.fragment() {
        out.push('#');
        out.push_str(fragment);
    }
    if let Ok(parsed) = Url::parse(&out) {
        *url = parsed;
    }
}

#[cfg(test)]
#[path = "url_components_tests.rs"]
mod tests;
