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
}

impl Machine {
    /// XHR §3.5.1. Parse at step 5 only, after method validation.
    pub fn open(
        &mut self,
        global: Global,
        method: &str,
        parse: impl FnOnce() -> Option<Url>,
        options: Open<'_>,
        response_type_empty: bool,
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
                if global == Global::ActiveWindow && (self.timeout != 0 || !response_type_empty) {
                    return Err(Error::InvalidAccess);
                }
                // Product policy, including workers (#11-xhr-synchronous-open-refused).
                return Err(Error::SynchronousUnsupported);
            }
        }
        let generation = self.generation.checked_add(1).ok_or(Error::Capacity)?;
        let stop = self.stop();
        self.generation = generation;
        self.request = Some(Request {
            method: method.to_owned(),
            url,
            headers: Vec::new(),
            body: None,
            with_credentials: self.credentials,
        });
        self.header_bytes = 0;
        self.response = None;
        self.received.clear();
        let notify = self.state != State::Opened;
        self.state = State::Opened;
        Ok(if let Some(id) = stop {
            Step::new(Action::Stop(id), Next::Opened(generation, notify))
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
        let request = self.editable()?;
        let mut bytes = value;
        while let [b' ' | b'\t' | b'\r' | b'\n', rest @ ..] = bytes {
            bytes = rest;
        }
        while let [rest @ .., b' ' | b'\t' | b'\r' | b'\n'] = bytes {
            bytes = rest;
        }
        // The Fetch predicates inspect ASCII delimiters. Keep the original bytes for delivery.
        let view = String::from_utf8_lossy(bytes);
        if !is_valid_header_name(name) || !is_valid_header_value(&view) {
            return Err(Error::Syntax);
        }
        if is_forbidden_request_header(&name.to_ascii_lowercase(), || view.as_ref()) {
            return Ok(());
        }
        let total = append(
            &mut request.headers,
            name,
            bytes,
            used,
            max_bytes,
            max_count,
        )?;
        self.header_bytes = total;
        Ok(())
    }
}

fn append(
    headers: &mut Headers,
    name: &str,
    value: &[u8],
    used: usize,
    limit: usize,
    count: usize,
) -> Result<usize, Error> {
    let existing = headers
        .iter_mut()
        .find(|(key, _)| name.eq_ignore_ascii_case(key));
    let overhead = if existing.is_some() { 2 } else { name.len() };
    let extra = overhead.checked_add(value.len()).ok_or(Error::Capacity)?;
    let total = used
        .checked_add(extra)
        .filter(|&n| n <= limit)
        .ok_or(Error::Capacity)?;
    if let Some((_, old)) = existing {
        old.try_reserve(extra).map_err(|_| Error::Capacity)?;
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
        data.try_reserve(value.len()).map_err(|_| Error::Capacity)?;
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
            append(&mut headers, "x", b"", usize::MAX, usize::MAX, 1),
            Err(Error::Capacity)
        );
        assert_eq!(headers[0].1, [255]);
    }
}
