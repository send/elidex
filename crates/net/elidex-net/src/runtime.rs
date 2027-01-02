//! One process-owned runtime for HTTP tasks and connection drivers.
//! Starting it is independent of any caller's deadline or cancellation.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, LazyLock, Mutex, OnceLock};
use std::time::Duration;
use tokio::runtime::{Handle, Runtime};

static NETWORK: LazyLock<Startup> = LazyLock::new(Startup::default);

thread_local! {
    static WORKER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn on_worker() -> bool {
    WORKER.get()
}

fn build() -> io::Result<Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .thread_name("elidex-http-io")
        .worker_threads(std::thread::available_parallelism().map_or(1, |n| n.get().min(4)))
        .on_thread_start(|| WORKER.set(true))
        .enable_all()
        .build()
}

#[derive(Default)]
struct Startup {
    started: AtomicBool,
    #[cfg(test)]
    launches: std::sync::atomic::AtomicUsize,
    result: OnceLock<io::Result<Runtime>>,
    lock: Mutex<()>,
    ready: Condvar,
    notify: tokio::sync::Notify,
    tls: OnceLock<bool>,
    tls_ready: tokio::sync::Notify,
}

impl Startup {
    fn start(&'static self, builder: impl FnOnce() -> io::Result<Runtime> + Send + 'static) {
        // Only elect a starter here. The result cell publishes the runtime.
        if self
            .started
            .compare_exchange(false, true, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        {
            #[cfg(test)]
            self.launches.fetch_add(1, Ordering::Relaxed);
            let launch = std::thread::Builder::new()
                .name("elidex-http".into())
                .spawn(move || {
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(builder))
                        .unwrap_or_else(|_| {
                            Err(io::Error::other("network runtime startup panicked"))
                        });
                    let started = result.is_ok();
                    self.publish(result);
                    if started {
                        self.prepare_tls(crate::tls::prepare_provider);
                    }
                });
            if let Err(error) = launch {
                self.publish(Err(error));
            }
        }
    }

    // Publish the runtime first so only HTTPS waits for the provider.
    fn prepare_tls(&self, prepare: impl FnOnce() -> bool + std::panic::UnwindSafe) {
        let success = std::panic::catch_unwind(prepare).unwrap_or(false);
        let _ = self.tls.set(success);
        self.tls_ready.notify_waiters();
    }

    async fn wait_tls(&self) -> Result<(), crate::NetError> {
        let ready = self.tls_ready.notified();
        if self.tls.get().is_none() {
            ready.await;
        }
        if self.tls.get() == Some(&true) {
            Ok(())
        } else {
            Err(crate::NetError::new(
                crate::NetErrorKind::TlsFailure,
                "TLS provider initialization failed",
            ))
        }
    }

    fn publish(&self, result: io::Result<Runtime>) {
        let guard = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _ = self.result.set(result);
        drop(guard);
        self.ready.notify_all();
        self.notify.notify_waiters();
    }

    fn handle(&self) -> io::Result<&Handle> {
        self.result
            .get()
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::TimedOut, "network runtime startup timed out")
            })?
            .as_ref()
            .map(Runtime::handle)
            .map_err(|e| io::Error::new(e.kind(), e.to_string()))
    }

    async fn wait_async(&self) -> io::Result<&Handle> {
        let ready = self.notify.notified();
        if self.result.get().is_none() {
            ready.await;
        }
        self.handle()
    }

    fn wait(&self, timeout: Duration) -> io::Result<&Handle> {
        let guard = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        drop(
            self.ready
                .wait_timeout_while(guard, timeout, |()| self.result.get().is_none())
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        self.handle()
    }
}

pub(crate) fn blocking(timeout: Duration) -> io::Result<&'static Handle> {
    if on_worker() {
        return Err(io::Error::other("blocking call from network worker"));
    }
    NETWORK.start(build);
    NETWORK.wait(timeout)
}

pub(crate) fn broker() -> io::Result<&'static Handle> {
    NETWORK.start(build);
    NETWORK.wait(Duration::from_secs(30))
}

/// The transport's request timeout covers this wait.
pub(crate) async fn acquire() -> Result<&'static Handle, crate::NetError> {
    NETWORK.start(build);
    NETWORK.wait_async().await.map_err(start_error)
}

pub(crate) async fn https_ready() -> Result<(), crate::NetError> {
    acquire().await?;
    NETWORK.wait_tls().await
}

pub(crate) fn start_error(e: io::Error) -> crate::NetError {
    let kind = if e.kind() == io::ErrorKind::TimedOut {
        crate::NetErrorKind::Timeout
    } else {
        crate::NetErrorKind::Other
    };
    crate::NetError::with_source(kind, "network runtime unavailable", e)
}

pub(crate) mod budget;
pub(crate) mod starts;

/// The last owner wakes the broker even when a connection attempt or a
/// resolver outlives its parent. Established drivers never inherit this.
pub(crate) struct Reservation {
    pub(crate) count: Option<budget::Count<'static>>,
    pub(crate) permit: Option<starts::Permit>,
    pub(crate) released: crossbeam_channel::Sender<(u64, starts::Class)>,
    #[cfg(test)]
    pub(crate) probe: Option<crossbeam_channel::Sender<Probe>>,
}

#[cfg(test)]
pub(crate) enum Probe {
    Lookup(crossbeam_channel::Sender<()>),
    IdleWithChild,
    Joining,
    Joined,
    Stopped,
}

impl Drop for Reservation {
    fn drop(&mut self) {
        let count = self.count.take().expect("live reservation");
        let id = count.client();
        drop(count);
        let permit = self.permit.take().expect("live start");
        let class = permit.class();
        drop(permit);
        let _ = self.released.send((id, class));
    }
}

tokio::task_local! {
    static SLOT: Option<std::sync::Arc<Reservation>>;
}

pub(crate) fn current_slot() -> Option<std::sync::Arc<Reservation>> {
    SLOT.try_with(Clone::clone).ok().flatten()
}

pub(crate) fn scoped<F: std::future::Future>(
    slot: Option<std::sync::Arc<Reservation>>,
    work: F,
) -> impl std::future::Future<Output = F::Output> {
    SLOT.scope(slot, work)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_https_waits_for_provider_and_observes_failure() {
        let startup = Startup::default();
        startup.publish(Ok(tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()));
        assert!(startup.wait(Duration::ZERO).is_ok());
        assert!(
            tokio::time::timeout(Duration::from_millis(1), startup.wait_tls())
                .await
                .is_err()
        );
        startup.prepare_tls(|| false);
        for _ in 0..2 {
            assert!(matches!(
                startup.wait_tls().await.unwrap_err().kind,
                crate::NetErrorKind::TlsFailure
            ));
        }
        startup
            .result
            .into_inner()
            .unwrap()
            .unwrap()
            .shutdown_background();
    }

    #[test]
    fn startup_failure_is_shared() {
        for fail in [false, true] {
            let startup: &'static Startup = Box::leak(Box::default());
            startup.start(move || {
                assert!(!fail, "startup probe");
                Err(io::Error::other("build failed"))
            });
            let first = startup.wait(Duration::from_secs(5)).unwrap_err();
            assert_eq!(first.kind(), io::ErrorKind::Other);
            startup.start(|| panic!("unexpected restart"));
            assert_eq!(startup.launches.load(Ordering::Relaxed), 1);
            assert_eq!(startup.handle().unwrap_err().to_string(), first.to_string());
        }
    }

    #[tokio::test]
    async fn a_late_runtime_serves_the_next_caller() {
        let startup: &'static Startup = Box::leak(Box::default());
        let (tx, rx) = std::sync::mpsc::channel();
        startup.start(move || {
            rx.recv().unwrap();
            tokio::runtime::Builder::new_current_thread().build()
        });
        assert_eq!(
            startup.wait(Duration::ZERO).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        assert!(
            tokio::time::timeout(Duration::from_millis(1), startup.wait_async())
                .await
                .is_err()
        );
        tx.send(()).unwrap();
        startup.start(|| panic!("unexpected restart"));
        assert_eq!(startup.launches.load(Ordering::Relaxed), 1);
        let handle = tokio::time::timeout(Duration::from_secs(5), startup.wait_async())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(startup.handle().unwrap().id(), handle.id());
    }

    #[tokio::test]
    async fn worker_rejects_synchronous_fetch() {
        let broker = crate::broker::spawn_network_process(crate::NetClient::default());
        let root = broker.create_renderer_handle();
        let rt = acquire().await.unwrap();
        rt.spawn(async move {
            assert!(on_worker());
            assert!(root.fetch_blocking(crate::Request::default()).is_err());
            assert!(blocking(Duration::ZERO).is_err());
            broker.shutdown();
        })
        .await
        .unwrap();
    }
}
