//! Admission for data URLs decoded outside the broker queue.
use super::NetworkHandle;
use crate::runtime::budget::{Body, Count, PROCESS};
use crate::{NetError, NetErrorKind, Request};

/// A local-only owner has no broker registration. Its ID comes from
/// the same allocator as registered clients and lasts across requests.
#[derive(Debug)]
pub(crate) struct LocalOwner(Option<u64>);

impl LocalOwner {
    pub(crate) fn new() -> Self {
        Self(super::registry::local_id())
    }

    #[cfg(test)]
    pub(crate) fn hold_metadata(&self) -> impl Sized {
        let id = self.0.unwrap();
        PROCESS.fill_metadata(id, id)
    }

    pub(crate) fn admit(&self, request: Request) -> Result<LocalData, NetError> {
        let id = self.0.ok_or_else(unavailable)?;
        LocalData::admit(id, id, request)
    }
}

fn unavailable() -> NetError {
    NetError::new(NetErrorKind::Other, "too many concurrent fetches")
}

/// One admitted data URL. Dropping queued work also releases its request.
#[must_use]
pub struct LocalData {
    url: url::Url,
    _charge: (Count<'static>, Body<'static>),
}

impl NetworkHandle {
    /// Admit a local fetch before scheduling or decoding it.
    ///
    /// # Errors
    /// Fails for a retired client, a non-data URL or a full account.
    pub fn admit_data(&self, request: Request) -> Result<LocalData, NetError> {
        if let Some(owner) = self.scope.local_owner() {
            return owner.admit(request);
        }
        let work = self
            .scope
            .registry()
            .client_work(self.client_id)
            .ok_or_else(|| NetError::new(NetErrorKind::Other, "network client retired"))?;
        LocalData::admit(self.client_id, work.tree, request)
    }
}

impl LocalData {
    fn admit(client: u64, tree: u64, request: Request) -> Result<Self, NetError> {
        if request.url.scheme() != "data" {
            return Err(NetError::new(
                NetErrorKind::InvalidDataUrl,
                "expected a data URL",
            ));
        }
        let charge = PROCESS
            .admit_request(client, tree, &request, false, false)
            .ok_or_else(unavailable)?;
        Ok(Self {
            url: request.url,
            _charge: charge,
        })
    }

    /// Consume the request without retaining its charge in the response.
    ///
    /// # Errors
    /// Returns the data URL processor's error for invalid input.
    pub fn response(self) -> Result<crate::Response, NetError> {
        crate::data_url::response(&self.url)
    }

    /// Decode once and keep the request alive through local processing.
    ///
    /// # Errors
    /// Returns the data URL processor's error for invalid input.
    pub fn decode<T>(
        self,
        consume: impl FnOnce(crate::data_url::DataUrl) -> T,
    ) -> Result<T, NetError> {
        crate::data_url::parse_data_url(&self.url).map(consume)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::make_get_request;

    #[test]
    fn local_request_releases_body_and_metadata_before_the_response_is_consumed() {
        let broker = crate::broker::spawn_network_process(crate::NetClient::default());
        let (root, main) = broker.create_root();
        let usage = || PROCESS.client_usage(main.client_id);
        let mut request = make_get_request("data:,text#fragment".parse().unwrap());
        request.body = bytes::Bytes::from_static(b"abc");
        request.headers.push(("a".into(), "b".into()));
        let metadata = request.url.as_str().len() + 3 + size_of::<(String, String)>() + 2;
        let data = main.admit_data(request).unwrap();
        assert_eq!(usage(), (1, 3, metadata as u64));
        let response = data.response().unwrap();
        assert_eq!(usage(), (0, 0, 0));
        assert_eq!(response.body.as_ref(), b"text");
        for bad in [
            "data:missing-comma",
            "data:;base64,!",
            "https://example.org/",
        ] {
            let request = make_get_request(bad.parse().unwrap());
            assert!(main
                .admit_data(request)
                .and_then(LocalData::response)
                .is_err());
            assert_eq!(usage(), (0, 0, 0));
        }
        root.end();
        assert!(main
            .admit_data(make_get_request("data:,ok".parse().unwrap()))
            .is_err());
        let failed = main.create_sibling_handle();
        for client in [&failed, &failed.create_sibling_handle()] {
            assert!(client
                .admit_data(make_get_request("data:,ok".parse().unwrap()))
                .is_err());
        }
        broker.shutdown();
    }

    #[test]
    fn disconnected_workers_use_the_owners_account() {
        let main = NetworkHandle::disconnected();
        let sibling = main.create_sibling_handle();
        let other = NetworkHandle::disconnected();
        let id = |h: &NetworkHandle| h.scope.local_owner().unwrap().0.unwrap();
        assert_ne!(id(&main), id(&other));
        let request = make_get_request("data:,x".parse().unwrap());
        let charge = sibling.admit_data(request).unwrap();
        assert_eq!(PROCESS.client_usage(id(&main)), (1, 0, 10));
        assert_eq!(PROCESS.client_usage(id(&other)), (0, 0, 0));
        drop(charge);
        assert_eq!(PROCESS.client_usage(id(&main)), (0, 0, 0));
    }
}
