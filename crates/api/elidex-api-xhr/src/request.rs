//! XHR §3.5.1–2. The binding supplies converted arguments and a URL parser
//! closed over the relevant settings object's base and character encoding.

use crate::{Action, Error, Event, Machine, Next, State, Step};
use elidex_api_fetch::{
    is_forbidden_method, is_forbidden_request_header, is_valid_header_name, is_valid_header_value,
    normalize_method,
};
use url::Url;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Global {
    InactiveWindow,
    ActiveWindow,
    Worker,
}

/// The two-argument overload never uses credentials supplied by script.
#[derive(Clone, Copy, Debug)]
pub enum Open<'a> {
    TwoArguments,
    Explicit {
        asynchronous: bool,
        username: Option<&'a str>,
        password: Option<&'a str>,
    },
}

/// Header values are ByteStrings, including bytes above 0x7f.
pub type Headers = Vec<(String, Vec<u8>)>;

#[derive(Debug)]
pub struct Request {
    pub method: String,
    pub url: Url,
    pub headers: Headers,
    pub body: Option<Vec<u8>>,
    pub with_credentials: bool,
    pub use_cors_preflight: bool,
}

/// Extracted XMLHttpRequestBodyInit and its Fetch metadata.
pub struct Body {
    pub bytes: Vec<u8>,
    pub content_type: Option<String>,
    pub text: bool,
}

impl Request {
    pub(super) fn apply_body(&mut self, body: Body) {
        self.body = Some(body.bytes);
        if let Some((_, value)) = self
            .headers
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
        {
            if body.text {
                let field: String = value.iter().copied().map(char::from).collect();
                if let Some(mut mime) = elidex_plugin::MimeType::parse(&field) {
                    // XHR §3.5.6 step 4. Preserve an absent or already UTF-8 charset.
                    if let Some(label) = mime
                        .parameter_mut("charset")
                        .filter(|s| !s.eq_ignore_ascii_case("UTF-8"))
                    {
                        *label = "UTF-8".into();
                        *value = mime
                            .serialize()
                            .chars()
                            .map(|ch| u8::try_from(ch).expect("isomorphic header"))
                            .collect();
                    }
                }
            }
        } else if let Some(mime) = body.content_type {
            self.headers
                .push(("Content-Type".into(), mime.into_bytes()));
        }
    }
}

impl Machine {
    /// XHR §3.5.1. Parse at step 5 only, after method validation.
    pub fn open(
        &mut self,
        global: Global,
        method: &str,
        parse: impl FnOnce() -> Option<Url>,
        options: Open<'_>,
    ) -> Result<Step, Error> {
        if global == Global::InactiveWindow {
            return Err(Error::InvalidState);
        }
        if !elidex_plugin::is_http_token(method) {
            return Err(Error::Syntax);
        }
        if is_forbidden_method(method) {
            return Err(Error::Security);
        }
        let method = normalize_method(method);
        let mut url = parse().ok_or(Error::Syntax)?;
        if let Open::Explicit {
            asynchronous,
            username,
            password,
        } = options
        {
            if url.has_host() {
                if let Some(user) = username {
                    let _ = url.set_username(user);
                }
                if let Some(pass) = password {
                    let _ = url.set_password(Some(pass));
                }
            }
            if !asynchronous {
                if global == Global::ActiveWindow
                    && (self.timeout != 0 || !self.response_type.is_empty())
                {
                    return Err(Error::InvalidAccess);
                }
                // Product policy, including workers (#11-xhr-synchronous-open-refused).
                return Err(Error::SynchronousUnsupported);
            }
        }
        let generation = self.generation.checked_add(1).ok_or(Error::Capacity)?;
        let amount = method.len();
        #[cfg(test)]
        let amount = self.reservation_override.unwrap_or(amount);
        let mut owned = String::new();
        owned.try_reserve(amount).map_err(|_| Error::Capacity)?;
        owned.push_str(method);
        let stop = self.stop();
        self.generation = generation;
        self.sending = false;
        self.upload.listener = false;
        self.request = Some(Request {
            method: owned,
            url,
            headers: Vec::new(),
            body: None,
            with_credentials: self.credentials,
            use_cors_preflight: false,
        });
        self.header_bytes = 0;
        self.header_index.clear();
        self.response = None;
        self.received.clear();
        let notify = self.state != State::Opened;
        self.state = State::Opened;
        Ok(if let Some(id) = stop {
            Step::new(Action::Stop(id), Next::Opened(notify))
        } else if notify {
            Step::event(Event::ReadyStateChange, Next::End)
        } else {
            Step::idle()
        })
    }

    /// XHR §3.5.2. The caller supplies the cumulative byte and entry budgets.
    pub fn set_request_header(
        &mut self,
        name: &str,
        value: &[u8],
        max_bytes: usize,
        max_count: usize,
    ) -> Result<(), Error> {
        let used = self.header_bytes;
        self.editable()?;
        let bytes = &value[elidex_api_fetch::normalized_header_range(value)];
        // The Fetch predicates inspect ASCII delimiters. Keep the original bytes for delivery.
        let mut view = String::new();
        view.try_reserve(bytes.len().checked_mul(2).ok_or(Error::Capacity)?)
            .map_err(|_| Error::Capacity)?;
        for &byte in bytes {
            view.push(char::from(byte));
        }
        if !is_valid_header_name(name) || !is_valid_header_value(&view) {
            return Err(Error::Syntax);
        }
        let mut lower = String::new();
        lower.try_reserve(name.len()).map_err(|_| Error::Capacity)?;
        lower.push_str(name);
        lower.make_ascii_lowercase();
        if is_forbidden_request_header(&lower, || &view) {
            return Ok(());
        }
        let index = self.header_index.get(&lower).copied();
        if index.is_none() {
            self.header_index
                .try_reserve(1)
                .map_err(|_| Error::Capacity)?;
        }
        let request = self.request.as_mut().ok_or(Error::InvalidState)?;
        let total = append(
            &mut request.headers,
            (name, index),
            bytes,
            used,
            max_bytes,
            max_count,
            |data, size| data.try_reserve(size).map_err(|_| Error::Capacity),
        )?;
        if index.is_none() {
            self.header_index.insert(lower, request.headers.len() - 1);
        }
        self.header_bytes = total;
        Ok(())
    }
}

fn append(
    headers: &mut Headers,
    (name, index): (&str, Option<usize>),
    value: &[u8],
    used: usize,
    limit: usize,
    count: usize,
    reserve: impl FnOnce(&mut Vec<u8>, usize) -> Result<(), Error>,
) -> Result<usize, Error> {
    let existing = index.map(|i| &mut headers[i]);
    let overhead = if existing.is_some() { 2 } else { name.len() };
    let extra = overhead.checked_add(value.len()).ok_or(Error::Capacity)?;
    let total = used
        .checked_add(extra)
        .filter(|&n| n <= limit)
        .ok_or(Error::Capacity)?;
    if let Some((_, old)) = existing {
        reserve(old, extra)?;
        old.extend_from_slice(b", ");
        old.extend_from_slice(value);
    } else {
        if headers.len() >= count {
            return Err(Error::Capacity);
        }
        let mut key = String::new();
        key.try_reserve(name.len()).map_err(|_| Error::Capacity)?;
        key.push_str(name);
        let mut data = Vec::new();
        reserve(&mut data, value.len())?;
        data.extend_from_slice(value);
        headers.try_reserve(1).map_err(|_| Error::Capacity)?;
        headers.push((key, data));
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overflow_leaves_author_headers_intact() {
        let mut headers = vec![("X".to_owned(), vec![255])];
        assert_eq!(
            append(
                &mut headers,
                ("x", Some(0)),
                b"",
                usize::MAX,
                usize::MAX,
                1,
                |_, _| panic!()
            ),
            Err(Error::Capacity)
        );
        assert_eq!(headers[0].1, [255]);
    }

    #[test]
    fn failed_reservation_keeps_new_and_combined_headers_atomic() {
        let mut headers = vec![("X".to_owned(), vec![255])];
        for (name, expected) in [("x", 3), ("Y", 1)] {
            assert_eq!(
                append(
                    &mut headers,
                    (name, (name == "x").then_some(0)),
                    b"a",
                    2,
                    8,
                    2,
                    |_, amount| {
                        assert_eq!(amount, expected);
                        Err(Error::Capacity)
                    }
                ),
                Err(Error::Capacity)
            );
            assert_eq!(headers, [("X".to_owned(), vec![255])]);
        }
    }
}
