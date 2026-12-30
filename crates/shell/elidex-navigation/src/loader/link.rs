//! Stylesheet link request settings (HTML §4.2.4.3, create a link request, step 4).
use super::{make_get_request, CrossOrigin, LoadError, SecurityOrigin};
use elidex_net::{CredentialsMode, Request, RequestMode};
use url::Url;

/// HTML §2.5.1, create a potential-CORS request, steps 1–4.
pub(super) fn request(
    base: &Url,
    href: &str,
    state: CrossOrigin,
    origin: &SecurityOrigin,
) -> Result<Request, LoadError> {
    let url = base
        .join(href)
        .map_err(|e| LoadError::InvalidUrl(e.to_string()))?;
    let (mode, credentials) = match state {
        CrossOrigin::Missing => (RequestMode::NoCors, CredentialsMode::Include),
        CrossOrigin::Anonymous => (RequestMode::Cors, CredentialsMode::SameOrigin),
        CrossOrigin::UseCredentials => (RequestMode::Cors, CredentialsMode::Include),
    };
    Ok(Request {
        origin: Some(origin.clone()),
        mode,
        credentials,
        ..make_get_request(url)
    })
}
