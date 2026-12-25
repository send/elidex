//! Script the I/O below the SSE adapter across the broker's worker thread.
//! Only reserved fixture hosts enter this path. No DNS fallback on a missed step.
use std::sync::Mutex;
use tokio::io::DuplexStream;

static STREAMS: Mutex<Vec<(url::Url, DuplexStream)>> = Mutex::new(Vec::new());

pub(crate) fn register(url: &url::Url) -> DuplexStream {
    let (client, server) = tokio::io::duplex(4096);
    STREAMS.lock().unwrap().push((url.clone(), client));
    server
}

pub(super) fn take(url: &url::Url) -> Option<DuplexStream> {
    if !url.host_str()?.ends_with(".sse-wire.test") {
        return None;
    }
    Some(remove(url).expect("unscripted SSE connection"))
}

pub(super) fn remove(url: &url::Url) -> Option<DuplexStream> {
    let mut streams = STREAMS.lock().unwrap();
    let index = streams.iter().position(|(u, _)| u == url)?;
    Some(streams.remove(index).1)
}
