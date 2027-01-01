//! Stylesheet link request settings (HTML §4.2.4.3, create a link request, step 4).
use super::{make_get_request, CrossOrigin, LoadError, SecurityOrigin};
use elidex_ecs::UrlEnvironment;
use elidex_net::Request;

pub(super) fn request(
    environment: &UrlEnvironment,
    href: &str,
    state: CrossOrigin,
    origin: &SecurityOrigin,
) -> Result<Request, LoadError> {
    let url = environment
        .parse(href)
        .map_err(|e| LoadError::InvalidUrl(e.to_string()))?;
    let (mode, credentials) = super::potential_cors_settings(state);
    Ok(Request {
        origin: Some(origin.clone()),
        mode,
        credentials,
        ..make_get_request(url.into_url())
    })
}
