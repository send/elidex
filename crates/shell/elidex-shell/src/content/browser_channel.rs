//! Content's endpoint owns the wake for the lifetime of the connection.
//! Neither initial-load failures nor later coordination sends need a frame.
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};

type Endpoint = LocalChannel<ContentToBrowser, BrowserToContent>;

pub(crate) struct BrowserChannel(Endpoint);

impl BrowserChannel {
    pub(crate) fn new(channel: Endpoint, wake: crate::WakeHandle) -> Self {
        Self(channel.with_send_wake(wake.into()))
    }
}

// Receive operations and sends all use the same, already armed endpoint.
impl std::ops::Deref for BrowserChannel {
    type Target = Endpoint;

    fn deref(&self) -> &Endpoint {
        &self.0
    }
}
