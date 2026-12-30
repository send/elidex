//! Stylesheet link request settings (HTML §4.2.4.3, create a link request, step 4).
use super::{make_get_request, CrossOrigin, LoadError, SecurityOrigin};
use elidex_net::Request;
use url::Url;

pub(super) fn request(
    base: &Url,
    href: &str,
    state: CrossOrigin,
    origin: &SecurityOrigin,
) -> Result<Request, LoadError> {
    let url = base
        .join(href)
        .map_err(|e| LoadError::InvalidUrl(e.to_string()))?;
    let (mode, credentials) = super::potential_cors_settings(state);
    Ok(Request {
        origin: Some(origin.clone()),
        mode,
        credentials,
        ..make_get_request(url)
    })
}
