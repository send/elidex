//! Unit + cancel-arm regression tests for the WebSocket I/O
//! thread.  Split out of `ws.rs` in slot #10.6a Copilot R6 HX26
//! once the file crossed the project's 1000-line convention.

use super::io_loop::{send_close_frame, send_frame, SendFrameOutcome};
use super::*;

struct Socket {
    worker: WsHandle,
    reader: crate::broker::Reader,
}
impl Socket {
    fn recv_timeout(
        &self,
        timeout: std::time::Duration,
    ) -> Result<WsEvent, crossbeam_channel::RecvTimeoutError> {
        let crate::broker::NetworkToRenderer::WebSocketEvent(_, event) =
            self.reader.recv(&self.worker.event_rx, timeout)?
        else {
            panic!("expected WS")
        };
        Ok(event)
    }
}
fn spawn_loopback(url: url::Url, protocols: Vec<String>, origin: String) -> Socket {
    let (reader, end) = crate::broker::fixture(true);
    let (_, port) = ws_command_channel();
    let worker = spawn_with_dial(
        url,
        protocols,
        origin,
        port,
        crate::connector::TcpDial::LOOPBACK,
        end,
    );
    Socket { worker, reader }
}

#[test]
fn streaming_policy_applies_before_both_upgrades() {
    for scheme in ["ws", "wss"] {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url =
            url::Url::parse(&format!("{scheme}://{}/", listener.local_addr().unwrap())).unwrap();
        let (reader, end) = crate::broker::fixture(true);
        let (_, port) = ws_command_channel();
        let worker = Socket {
            reader,
            worker: spawn_ws_thread_with_port(url, vec![], "http://example.com".into(), port, end),
        };
        assert!(matches!(
            worker.recv_timeout(std::time::Duration::from_secs(3)),
            Ok(WsEvent::Closed {
                code: 1006,
                failed: true,
                was_clean: false,
                ..
            })
        ));
        worker.worker.thread.unwrap().join().unwrap();
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
}

#[test]
fn ws_id_unique() {
    let a = WsId::next();
    let b = WsId::next();
    assert_ne!(a, b);
}

#[test]
fn ws_id_copy_clone() {
    let a = WsId::next();
    let b = a;
    assert_eq!(a, b);
}

#[test]
fn ws_command_debug() {
    let cmd = WsCommand::SendText("hello".to_string());
    let debug = format!("{cmd:?}");
    assert!(debug.contains("SendText"));
}

#[test]
fn ws_event_debug() {
    let evt = WsEvent::Connected {
        protocol: "chat".to_string(),
        extensions: String::new(),
    };
    let debug = format!("{evt:?}");
    assert!(debug.contains("Connected"));
}

#[test]
fn ws_event_closed() {
    let evt = WsEvent::Closed {
        code: 1000,
        reason: "normal".to_string(),
        was_clean: true,
        failed: false,
    };
    if let WsEvent::Closed {
        code,
        reason,
        was_clean,
        ..
    } = evt
    {
        assert_eq!(code, 1000);
        assert_eq!(reason, "normal");
        assert!(was_clean);
    } else {
        panic!("expected Closed");
    }
}

#[test]
fn ws_event_buffered_amount() {
    let evt = WsEvent::BytesSent(42);
    if let WsEvent::BytesSent(n) = evt {
        assert_eq!(n, 42);
    } else {
        panic!("expected BytesSent");
    }
}

#[test]
fn ws_event_text_message() {
    let evt = WsEvent::TextMessage("hello".to_string());
    if let WsEvent::TextMessage(data) = evt {
        assert_eq!(data, "hello");
    } else {
        panic!("expected TextMessage");
    }
}

#[test]
fn ws_event_binary_message() {
    let evt = WsEvent::BinaryMessage(vec![1, 2, 3]);
    if let WsEvent::BinaryMessage(data) = evt {
        assert_eq!(data, vec![1, 2, 3]);
    } else {
        panic!("expected BinaryMessage");
    }
}

/// Slot #10.6a regression: the WebSocket I/O thread must
/// observe a [`CancelHandle::cancel`] AND the dropped
/// `command_tx` and exit within bounded time, even when the
/// peer is silent post-`accept` and the worker is parked
/// inside `tokio_tungstenite::connect_async`'s response
/// read.  Pre-fix the handshake await had no cancel arm —
/// dropping `command_tx` was invisible because the worker
/// hadn't reached its post-handshake `tokio::select!` yet,
/// and the broker's `close_all_for_client` removed the
/// `WsHandle` while the worker was still alive (detached
/// thread that survived `np.shutdown()` until TCP keepalive
/// timed out).  Post-fix the handshake's `tokio::select!`
/// against `cancel.cancelled()` aborts the read future
/// immediately.  This is the same teardown sequence
/// `crate::broker::dispatch::NetworkProcessState::close_all_for_client`
/// drives at the broker level.
///
/// Verified by binding a `TcpListener` that accepts the
/// connection and never replies — the worker is parked in
/// the response-read state.  We then trigger
/// `handle.worker.cancel.cancel()` + `drop(handle.worker.command_tx)` and
/// `handle.worker.thread.take().unwrap().join()` within a 1-second
/// deadline.  A regression that left the cancel arm out
/// would block the join until the test's `.expect("...")`
/// timeout fires (or, in `panic = "abort"` builds, until
/// the OS kills the thread on process exit).
#[test]
fn ws_worker_exits_on_cancel_during_silent_handshake() {
    use std::io::Read;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_for_server = Arc::clone(&stop);

    let server = std::thread::spawn(move || {
        // Single connection only — the test client makes
        // exactly one connect attempt.
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
        let mut buf = [0u8; 4096];
        // Read and discard the upgrade request, then go
        // silent — the worker is now parked on response
        // read and will never get a reply from us.
        let _ = stream.read(&mut buf);
        // Block on read until client disconnects (Ok(0))
        // OR until the test signals stop (via shutdown
        // + drop), at which point we just exit.
        while !stop_for_server.load(Ordering::SeqCst) {
            match stream.read(&mut buf) {
                Ok(0) | Err(_) => return, // client gone
                Ok(_) => {}               // stray data — keep waiting
            }
        }
    });

    let url = url::Url::parse(&format!("ws://127.0.0.1:{}/", addr.port())).unwrap();
    let mut handle = spawn_loopback(url, Vec::new(), "http://example.com".to_string());

    // Yield so the worker reaches the response-read await
    // (TCP connect + request write happen synchronously
    // on loopback; the read await is where cancel will
    // bite).
    std::thread::sleep(std::time::Duration::from_millis(80));

    let started = std::time::Instant::now();
    handle.worker.cancel.cancel();
    drop(handle.worker.command_tx);
    let thread = handle.worker.thread.take().expect("thread set on spawn");
    // Fail-fast: poll `is_finished` against the 1-second
    // deadline rather than calling `join()` directly.  An
    // unconditional `thread.join()` would block forever on
    // a regression and the elapsed-time assertion below
    // would only run AFTER the join returned — i.e. never,
    // until the test harness's overall deadline fired
    // (slot #10.6a Copilot R1 HX6).
    let deadline = started + std::time::Duration::from_secs(1);
    while !thread.is_finished() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        thread.is_finished(),
        "ws worker did not exit within 1s of cancel + drop — handshake select missing cancel arm?"
    );
    thread.join().expect("worker thread panicked");

    // Tear down the server fixture deterministically.
    // After the worker has exited (asserted above) its TCP
    // socket is closed, so the server's blocking `read`
    // returns Ok(0) and the server thread exits via its
    // disconnect branch.  Assert the join succeeds within a
    // bounded window — failing here would indicate a real
    // fixture-leak regression that would otherwise hide
    // sockets / open resources in the shared test process
    // and silently flake later tests (slot #10.6a Copilot
    // R3 HX12).
    stop.store(true, Ordering::SeqCst);
    let join_deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while !server.is_finished() && std::time::Instant::now() < join_deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        server.is_finished(),
        "server fixture thread did not exit within 2s — leaking thread + listener resources \
         into subsequent tests; check that the worker actually closed the socket"
    );
    server.join().expect("server fixture thread panicked");
}

/// Test fixture for the [`send_frame`] / [`send_close_frame`]
/// cancel-arm regressions (slot #10.6a Copilot R2 HX8 +
/// HX9): a [`futures_util::Sink`] whose `poll_ready` /
/// `poll_flush` / `poll_close` always return `Pending` so
/// the inner `write.send().await` future never resolves on
/// its own.  Models a peer that has stopped reading the
/// TCP socket (kernel send buffer full) without binding a
/// real TCP stream — the helper's cancel arm is the only
/// thing that can wake the future.
struct HangingSink;

impl futures_util::Sink<tokio_tungstenite::tungstenite::Message> for HangingSink {
    type Error = tokio_tungstenite::tungstenite::Error;

    fn poll_ready(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<(), Self::Error>> {
        // Always pending: the test relies on `cancel.race`
        // being the only resolution.
        std::task::Poll::Pending
    }

    fn start_send(
        self: std::pin::Pin<&mut Self>,
        _item: tokio_tungstenite::tungstenite::Message,
    ) -> Result<(), Self::Error> {
        // Unreachable because `poll_ready` is always
        // `Pending`, but the trait requires a body.
        unreachable!("HangingSink::poll_ready never returns Ready")
    }

    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<(), Self::Error>> {
        std::task::Poll::Pending
    }

    fn poll_close(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<(), Self::Error>> {
        std::task::Poll::Pending
    }
}

/// Slot #10.6a (Copilot R2 HX8) regression: a peer that
/// stops reading TCP can fill the kernel send buffer such
/// that `write.send(msg).await` never resolves — without a
/// cancel arm, the broker's `thread.join()` would block for
/// the full TCP timeout (minutes).  [`send_frame`] now
/// races each `write.send` against `cancel.cancelled()`;
/// this test verifies cancel preempts a pending send within
/// bounded time and the helper returns
/// [`SendFrameOutcome::Cancelled`].
#[tokio::test]
async fn send_frame_returns_cancelled_when_write_blocks() {
    let mut sink = HangingSink;
    let (evt_tx, _evt_rx) = crossbeam_channel::unbounded::<WsEvent>();
    let cancel = CancelHandle::new();
    let cancel_for_trigger = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        cancel_for_trigger.cancel();
    });
    let started = std::time::Instant::now();
    let outcome = send_frame(
        &mut sink,
        tokio_tungstenite::tungstenite::Message::Text("hi".into()),
        &evt_tx,
        &cancel,
    )
    .await;
    let elapsed = started.elapsed();
    assert!(
        matches!(outcome, SendFrameOutcome::Cancelled),
        "expected SendFrameOutcome::Cancelled when cancel fires before write completes, got {outcome:?}"
    );
    assert!(
        elapsed < std::time::Duration::from_millis(500),
        "send_frame blocked for {elapsed:?} — cancel arm of write.send() select missing?"
    );
}

/// Slot #10.6a (Copilot R5 HX24) regression: a peer that
/// stops reading TCP can fill the kernel send buffer and
/// keep `write.send(msg).await` blocked indefinitely — even
/// a JS-initiated `WebSocket.close()` would queue behind
/// the in-flight send and only complete once the OS-level
/// TCP keepalive fired (minutes / hours).  [`send_frame`]
/// adds a [`WS_OP_TIMEOUT`] arm to its `tokio::select!`
/// race so the worst case is bounded to a deterministic
/// upper limit.  The test uses `start_paused = true` so the
/// virtual clock auto-advances to the timeout's wakeup as
/// soon as the runtime sees all tasks pending — no real
/// wall-clock time elapses.
#[tokio::test(start_paused = true)]
async fn send_frame_returns_send_err_on_write_timeout() {
    let mut sink = HangingSink;
    let (evt_tx, evt_rx) = crossbeam_channel::unbounded::<WsEvent>();
    let cancel = CancelHandle::new();
    let outcome = send_frame(
        &mut sink,
        tokio_tungstenite::tungstenite::Message::Text("hi".into()),
        &evt_tx,
        &cancel,
    )
    .await;
    assert!(
        matches!(outcome, SendFrameOutcome::SendErr),
        "expected SendFrameOutcome::SendErr after WS_OP_TIMEOUT elapses, got {outcome:?}"
    );
    assert!(matches!(
        evt_rx.try_recv(),
        Ok(WsEvent::Closed {
            code: 1006,
            failed: true,
            was_clean: false,
            ..
        })
    ));
    assert!(evt_rx.try_recv().is_err());
}

/// Slot #10.6a (Copilot R2 HX9) regression: same hazard as
/// [`send_frame_returns_cancelled_when_write_blocks`], but
/// for the close-frame send path used inside the
/// `WsCommand::Close` and `cmd_rx == None` branches of
/// [`super::io_loop::ws_io_loop`].  [`send_close_frame`]
/// returns `true` to signal the caller that cancel preempted
/// the send — the caller is expected to `return` from the
/// worker without running further write paths.
#[tokio::test]
async fn send_close_frame_returns_true_when_write_blocks() {
    let mut sink = HangingSink;
    let cancel = CancelHandle::new();
    let cancel_for_trigger = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        cancel_for_trigger.cancel();
    });
    let started = std::time::Instant::now();
    let cancelled =
        send_close_frame(&mut sink, Some(1001), "navigated away".to_string(), &cancel).await;
    let elapsed = started.elapsed();
    assert!(
        cancelled,
        "send_close_frame must return true when cancel fires before the close frame is sent"
    );
    assert!(
        elapsed < std::time::Duration::from_millis(500),
        "send_close_frame blocked for {elapsed:?} — cancel arm of write.send() select missing?"
    );
}

/// Slot #10.6a (Copilot R5 HX25) regression: same hazard as
/// the [`send_frame`] timeout, but for the close-frame send
/// path.  Without the timeout arm a JS `WebSocket.close()`
/// against a peer that has stopped reading the socket would
/// hang in `write.send(close_msg).await` for the OS-level
/// TCP keepalive (minutes / hours).  [`send_close_frame`]
/// now races cancel | timeout | write — when the timeout
/// arm wins it returns `true` so the caller exits the
/// worker without further write paths, matching the cancel
/// path's exit semantics.
#[tokio::test(start_paused = true)]
async fn send_close_frame_returns_true_on_write_timeout() {
    let mut sink = HangingSink;
    let cancel = CancelHandle::new();
    let cancelled =
        send_close_frame(&mut sink, Some(1001), "navigated away".to_string(), &cancel).await;
    assert!(
        cancelled,
        "send_close_frame must return true when WS_OP_TIMEOUT elapses with the write still pending"
    );
}

impl std::fmt::Debug for SendFrameOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SendFrameOutcome::Ok => write!(f, "Ok"),
            SendFrameOutcome::SendErr => write!(f, "SendErr"),
            SendFrameOutcome::Cancelled => write!(f, "Cancelled"),
        }
    }
}

#[test]
fn feedback_order_close_during_pending_upgrade() {
    use std::time::Duration;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = url::Url::parse(&format!("wss://{}/", listener.local_addr().unwrap())).unwrap();
    let handle = spawn_loopback(url, vec![], "https://example.com".into());
    let (_silent_peer, _) = listener.accept().unwrap();
    handle
        .worker
        .command_tx
        .send(WsCommand::Close(Some(1000), String::new()))
        .unwrap();
    let terminal = handle.recv_timeout(Duration::from_secs(2));
    handle.worker.cancel.cancel();
    handle.worker.thread.unwrap().join().unwrap();
    assert!(
        matches!(
            terminal,
            Ok(WsEvent::Closed {
                code: 1006,
                failed: true,
                was_clean: false,
                ..
            })
        ),
        "{terminal:?}"
    );
}

#[test]
fn feedback_order_worker_reports_closing_before_peer_reply() {
    use std::time::Duration;
    let (handle, mut peer) = connected_loopback_pair();
    handle
        .worker
        .command_tx
        .send(WsCommand::Close(Some(1000), String::new()))
        .unwrap();
    assert!(peer.read().unwrap().is_close());
    let started = handle.recv_timeout(Duration::from_secs(3)).unwrap();
    assert!(matches!(started, WsEvent::ClosingHandshakeStarted));
    // The server flushes its automatic reply and can report handshake completion.
    assert!(matches!(
        peer.flush(),
        Ok(()) | Err(tokio_tungstenite::tungstenite::Error::ConnectionClosed)
    ));
    assert!(matches!(
        handle.recv_timeout(Duration::from_secs(3)).unwrap(),
        WsEvent::Closed {
            code: 1000,
            was_clean: true,
            failed: false,
            ..
        }
    ));
    handle.worker.thread.unwrap().join().unwrap();
}

fn connected_loopback_pair() -> (
    Socket,
    tokio_tungstenite::tungstenite::WebSocket<std::net::TcpStream>,
) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = url::Url::parse(&format!("ws://{}/", listener.local_addr().unwrap())).unwrap();
    let handle = spawn_loopback(url, vec![], "http://example.com".into());
    let (stream, _) = listener.accept().unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(3)))
        .unwrap();
    let peer = tokio_tungstenite::tungstenite::accept(stream).unwrap();
    assert!(matches!(
        handle
            .recv_timeout(std::time::Duration::from_secs(3))
            .unwrap(),
        WsEvent::Connected { .. }
    ));
    (handle, peer)
}

#[test]
fn feedback_order_peer_close_sends_reply_before_clean_terminal() {
    use std::time::Duration;
    let (handle, mut peer) = connected_loopback_pair();
    peer.close(None).unwrap();
    let rx = &handle;
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(3)).unwrap(),
        WsEvent::ClosingHandshakeStarted
    ));
    assert!(peer.read().unwrap().is_close());
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(3)).unwrap(),
        WsEvent::Closed {
            code: 1005,
            was_clean: true,
            failed: false,
            ..
        }
    ));
    handle.worker.thread.unwrap().join().unwrap();
}

/// Exercise the broker directly, bypassing constructor validation. A valid offer
/// reaches TCP accept. Invalid offers must report failure before connecting.
async fn broker_attempts_connection(protocols: &[&str]) -> bool {
    use std::time::Duration;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = url::Url::parse(&format!("ws://{}/", listener.local_addr().unwrap())).unwrap();
    let (_cmd_tx, cmd_rx) = mpsc::unbounded_channel();
    let (evt_tx, evt_rx) = crossbeam_channel::unbounded();
    let worker = io_loop::ws_io_loop(
        url,
        protocols.iter().map(|s| (*s).to_owned()).collect(),
        "http://example.com".into(),
        cmd_rx,
        evt_tx,
        (CancelHandle::new(), CancelHandle::new()),
        crate::connector::TcpDial::LOOPBACK,
    );
    tokio::select! {
        accepted = listener.accept() => {
            accepted.unwrap();
            true
        }
        () = worker => {
            assert!(matches!(evt_rx.try_recv(), Ok(WsEvent::Closed {
                code: 1006, failed: true, was_clean: false, ..
            })));
            let listener = listener.into_std().unwrap();
            assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
            false
        }
        () = tokio::time::sleep(Duration::from_secs(3)) => panic!("broker did not respond"),
    }
}

#[tokio::test]
async fn broker_rejects_comma_in_one_protocol() {
    assert!(!broker_attempts_connection(&["chat,extra"]).await);
}

#[tokio::test]
async fn broker_rejects_duplicate_protocols() {
    assert!(!broker_attempts_connection(&["chat", "chat"]).await);
}

#[tokio::test]
async fn broker_accepts_valid_protocol() {
    assert!(broker_attempts_connection(&["chat"]).await);
}
