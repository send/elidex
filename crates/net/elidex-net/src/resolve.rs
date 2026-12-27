//! A running OS lookup owns the fetch reservation until it returns.
//! Dropping the receiver never waits for the resolver thread.

use std::io;

pub(crate) async fn run<T: Send + 'static>(
    lookup: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> io::Result<T> {
    let slot = crate::runtime::current_slot();
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::Builder::new()
        .name("elidex-resolver".into())
        .spawn(move || {
            #[cfg(test)]
            if let Some(probe) = slot.as_ref().and_then(|s| s.probe.as_ref()) {
                let (release, wait) = crossbeam_channel::bounded(1);
                let _ = probe.send(crate::runtime::Probe::Lookup(release));
                let _ = wait.recv();
            }
            let _ = tx.send(lookup());
            drop(slot);
        })?;
    rx.await.map_err(io::Error::other)?
}
