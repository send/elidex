//! Content's endpoint owns the wake for the lifetime of the connection.
//! No send needs a frame.
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};

type Endpoint = LocalChannel<ContentToBrowser, BrowserToContent>;

pub(crate) struct BrowserChannel {
    endpoint: Endpoint,
    pub(super) navigation: Option<elidex_net::broker::RootNavigation>,
}

impl BrowserChannel {
    pub(crate) fn new(channel: Endpoint, wake: crate::WakeHandle) -> Self {
        Self {
            endpoint: channel.with_send_wake(wake.into()),
            navigation: None,
        }
    }
}

// Receive operations and sends all use the same, already armed endpoint.
impl std::ops::Deref for BrowserChannel {
    type Target = Endpoint;

    fn deref(&self) -> &Endpoint {
        &self.endpoint
    }
}
