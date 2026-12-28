//! Async I/O loop + per-frame helpers for [`super::WsHandle`].
//!
//! Split out of `ws.rs` in slot #10.6a Copilot R6 HX26 once the
//! file crossed the project's 1000-line convention.  All items
//! are `pub(super)` so the `tests` module can exercise
//! the cancel / timeout arms directly without exposing them
//! outside the crate.

use std::sync::Arc;
use std::time::Duration;

use crate::broker::realtime::Feedback;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite;

use super::{WsCommand, WsEvent, WS_OP_TIMEOUT};
use crate::CancelHandle;

/// Send an abnormal-close error event.
///
/// The registered sink commits the terminal before waking the broker.
pub(super) fn send_abnormal_close(evt_tx: &impl Feedback<WsEvent>) {
    let _ = evt_tx.send(WsEvent::failure());
}

/// Outcome of [`send_frame`] — distinguishes a normal abort
/// (caller should run the standard close-write path) from a
/// cancel-driven abort (caller should `return` immediately
/// because the broker is tearing the worker down).
pub(super) enum SendFrameOutcome {
    /// Frame was sent successfully (or the send failed and an
    /// abnormal-close event was already pushed); caller should
    /// continue the main loop.
    Ok,
    /// `write.send` returned an error; caller should `return`
    /// from the worker (abnormal close already emitted).
    SendErr,
    /// The cancel signal fired while the send was in flight or
    /// queued; caller should `return` immediately without
    /// running any further write paths.  The peer may not
    /// observe this frame, which is acceptable because the
    /// broker has already declared the worker dead (slot #10.6a
    /// HX5).
    Cancelled,
}

/// Internal outcome of [`send_frame`]'s `tokio::select!` race.
/// Hoisted to the module scope (rather than nested in the
/// function body) to satisfy clippy's
/// `items_after_statements`.
enum SendFrameSelectOutcome {
    Cancelled,
    TimedOut,
    Sent(Result<(), tokio_tungstenite::tungstenite::Error>),
}

/// Send a WebSocket frame and update buffered byte tracking.
///
/// The JS layer increments `bufferedAmount` synchronously when `send()` is called.
/// After successful transmission, we decrement by the sent length. On error,
/// the connection is closed (bufferedAmount becomes irrelevant).
///
/// The send is wrapped in a `tokio::select!` against
/// `cancel.cancelled()` so a peer that stops reading TCP
/// (filling the kernel send buffer) cannot block the worker
/// indefinitely.  Without the cancel arm `write.send().await`
/// would await the full TCP timeout (minutes) before
/// `close_all_for_client`'s `thread.join()` could complete
/// (slot #10.6a HX5).
pub(super) async fn send_frame(
    write: &mut (impl futures_util::SinkExt<
        tokio_tungstenite::tungstenite::Message,
        Error = tokio_tungstenite::tungstenite::Error,
    > + Unpin),
    msg: tokio_tungstenite::tungstenite::Message,
    evt_tx: &impl Feedback<WsEvent>,
    cancel: &CancelHandle,
) -> SendFrameOutcome {
    let len = msg.len() as u64;
    // Three-arm race: cancel | timeout | write.  The timeout arm
    // bounds JS-initiated close against a peer that has stopped
    // reading TCP — without it `write.send` would hang for the
    // OS-level keepalive timeout (slot #10.6a Copilot R5 HX24).
    let outcome = tokio::select! {
        biased;
        () = cancel.cancelled() => SendFrameSelectOutcome::Cancelled,
        () = tokio::time::sleep(WS_OP_TIMEOUT) => SendFrameSelectOutcome::TimedOut,
        res = write.send(msg) => SendFrameSelectOutcome::Sent(res),
    };
    match outcome {
        SendFrameSelectOutcome::Cancelled => SendFrameOutcome::Cancelled,
        SendFrameSelectOutcome::TimedOut | SendFrameSelectOutcome::Sent(Err(_)) => {
            send_abnormal_close(evt_tx);
            SendFrameOutcome::SendErr
        }
        SendFrameSelectOutcome::Sent(Ok(())) => {
            let _ = evt_tx.send(WsEvent::BytesSent(len));
            SendFrameOutcome::Ok
        }
    }
}

/// Send a WebSocket Close frame, racing the write against the
/// cancel signal. Returns true on cancellation, timeout or write failure.
pub(super) async fn send_close_frame(
    write: &mut (impl futures_util::SinkExt<
        tokio_tungstenite::tungstenite::Message,
        Error = tokio_tungstenite::tungstenite::Error,
    > + Unpin),
    code: Option<u16>,
    reason: String,
    cancel: &CancelHandle,
) -> bool {
    let frame = code.map(
        |code| tokio_tungstenite::tungstenite::protocol::CloseFrame {
            code: code.into(),
            reason: reason.into(),
        },
    );
    let close_msg = tokio_tungstenite::tungstenite::Message::Close(frame);
    // Three-arm race: cancel | timeout | write.  Same rationale
    // as [`send_frame`]: a peer that has stopped reading would
    // otherwise block this `await` for the OS-level TCP timeout,
    // hanging JS-initiated close indefinitely (slot #10.6a
    // Copilot R5 HX25).  On timeout we treat the close-frame
    // send as failed — the caller's next step is to exit anyway,
    // and the connection is being torn down regardless, so a
    // partial send leaves the worker in the same state as a
    // dropped TCP connection.
    tokio::select! {
        biased;
        () = cancel.cancelled() => true,
        () = tokio::time::sleep(WS_OP_TIMEOUT) => true,
        res = write.send(close_msg) => res.is_err(),
    }
}

/// Async WebSocket I/O loop running inside the thread's tokio runtime.
#[allow(clippy::too_many_lines)]
pub(super) async fn ws_io_loop(
    url: url::Url,
    protocols: Vec<String>,
    origin: String,
    mut cmd_rx: mpsc::UnboundedReceiver<WsCommand>,
    evt_tx: impl Feedback<WsEvent>,
    (opening, cancel): (CancelHandle, CancelHandle),
    dial: crate::connector::TcpDial,
) {
    use futures_util::StreamExt;

    // Renderer input crosses a trust boundary. Enforce WebSockets §3.1
    // constructor step 9 here too, before joining offers into a header.
    if elidex_api_ws::validate_ws_protocols(&protocols).is_err() {
        send_abnormal_close(&evt_tx);
        return;
    }

    // Build an RFC 6455 §4.1 request with tungstenite's generated upgrade headers.
    let Ok(uri) = url.as_str().parse() else {
        send_abnormal_close(&evt_tx);
        return;
    };
    let mut request = tungstenite::ClientRequestBuilder::new(uri).with_header("Origin", origin);
    for protocol in protocols {
        request = request.with_sub_protocol(protocol);
    }

    // Perform the WebSocket handshake with message size limits.
    let mut ws_config = tungstenite::protocol::WebSocketConfig::default();
    ws_config.max_message_size = Some(4 << 20); // 4 MiB
    ws_config.max_frame_size = Some(1 << 20); // 1 MiB

    // WebSocket upgrades use HTTP/1.1 with the workspace TLS configuration.
    let tls_connector = if url.scheme() == "wss" {
        let mut ws_tls_config = (*crate::tls::build_tls_config()).clone();
        ws_tls_config.alpn_protocols.clear();
        Some(tokio_tungstenite::Connector::Rustls(Arc::new(
            ws_tls_config,
        )))
    } else {
        None
    };
    let connect_fut = async {
        use tungstenite::client::IntoClientRequest;
        if evt_tx.connection().is_some_and(|end| !end.permits()) {
            return None;
        }
        // Validate headers before starting the transport, as the combined
        // handshake helper does.
        let request = request.into_client_request().ok()?;
        if !matches!(url.scheme(), "ws" | "wss") {
            return None;
        }
        let host = url.host_str()?;
        let port = url.port_or_known_default()?;
        let tcp = dial.connect(host, port).await.ok()?;
        tokio_tungstenite::client_async_tls_with_config(
            request,
            tcp,
            Some(ws_config),
            tls_connector,
        )
        .await
        .ok()
    };
    let upgrade = tokio::select! {
        biased;
        () = opening.cancelled() => None,
        () = cancel.cancelled() => None,
        // WebSockets §3.1: close is the only permitted script command during
        // the upgrade. A queued close or a dropped sender abandons the attempt.
        _ = cmd_rx.recv() => None,
        () = tokio::time::sleep(WS_OP_TIMEOUT) => None,
        result = connect_fut => result,
    };
    let Some((ws_stream, response)) = upgrade else {
        send_abnormal_close(&evt_tx);
        return;
    };

    // The upgrade future may have read the 101 in the same poll that a
    // renderer close entered the command FIFO. Commit establishment only
    // after observing the queue empty. Later closes follow Connected.
    if !matches!(cmd_rx.try_recv(), Err(mpsc::error::TryRecvError::Empty)) {
        send_abnormal_close(&evt_tx);
        return;
    }

    // Extract negotiated protocol and extensions from the response.
    let protocol = response
        .headers()
        .get("Sec-WebSocket-Protocol")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let extensions = response
        .headers()
        .get("Sec-WebSocket-Extensions")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();

    if evt_tx
        .send(WsEvent::Connected {
            protocol,
            extensions,
        })
        .is_err()
    {
        return; // Content thread dropped receiver.
    }

    // Split the stream into read and write halves.
    let (write, read) = ws_stream.split();
    established(write, read, cmd_rx, evt_tx, cancel).await;
}

#[allow(clippy::too_many_lines)]
pub(super) async fn established(
    mut write: impl futures_util::Sink<tungstenite::Message, Error = tungstenite::Error> + Unpin,
    mut read: impl futures_util::Stream<Item = tungstenite::Result<tungstenite::Message>> + Unpin,
    mut cmd_rx: mpsc::UnboundedReceiver<WsCommand>,
    evt_tx: impl Feedback<WsEvent>,
    cancel: CancelHandle,
) {
    use futures_util::{SinkExt, StreamExt};

    let mut close_sent = false;
    let mut close_sent_at = tokio::time::Instant::now();
    // `cmd_rx_open` gates the cmd_rx arm of the select.  After
    // the broker drops `command_tx` (`close_all_for_client`'s
    // Phase 1) the channel is permanently disconnected and
    // `cmd_rx.recv()` resolves to `Ready(None)` forever — keeping
    // it in the select would tight-loop the worker.  We observe
    // the disconnect once, transition into "drain reciprocal
    // close" mode by clearing this flag, and let the close
    // handshake play out via the read arm + the close-deadline
    // sleep arm (slot #10.6a Copilot R4 HX18).
    let mut cmd_rx_open = true;

    loop {
        // 30-second close-handshake deadline as a tokio
        // [`Instant`].  Computed every iteration so the sleep
        // arm always points at the right wall-clock moment;
        // the arm only fires when `close_sent` is true (see the
        // `if close_sent` guard below).
        let close_deadline = close_sent_at + Duration::from_secs(30);

        // No `biased;` here: a 3-arm select with biased ordering
        // would let a continuously-readable `read.next()` arm
        // starve `cmd_rx` (and vice versa) under heavy
        // unidirectional traffic, breaking JS-side `send()` /
        // `close()` responsiveness.  Tokio's default fair
        // selection gives every arm an equal probability per
        // poll, which keeps cancel responsive (the cancelled
        // future is always-ready once `cancel.cancel()` fires
        // and wins within bounded polls) without the starvation
        // hazard (slot #10.6a HX3).
        tokio::select! {
            // Broker-driven teardown: skip clean-close negotiation
            // and exit immediately so `close_all_for_client`'s
            // `thread.join()` returns within bounded time even if
            // the peer is silent on `read.next()`.
            () = cancel.cancelled() => {
                send_abnormal_close(&evt_tx);
                return;
            }
            // RFC 6455 §7.1.1: the close handshake has a
            // bounded wait.  Pre-fix the equivalent check ran
            // AFTER the select returned, but if the peer goes
            // silent and `cmd_tx` stays open (the JS-driven
            // `WebSocket.close()` path) all three arms are
            // pending and the loop never re-iterates — the
            // worker would stay stuck in CLOSING forever (slot
            // #10.6a Copilot R4 HX19).  Wiring the deadline as
            // a select arm with `if close_sent` makes the
            // timeout reactive: it never fires before close was
            // initiated and never lets a silent peer hold the
            // worker beyond 30 s after.
            () = tokio::time::sleep_until(close_deadline), if close_sent => {
                send_abnormal_close(&evt_tx);
                return;
            }
            ws_msg = read.next() => {
                match ws_msg {
                    Some(Ok(tungstenite::Message::Close(frame))) => {
                        let mut clean = true;
                        if !close_sent {
                            let _ = evt_tx.send(WsEvent::ClosingHandshakeStarted);
                            // Tungstenite queued the reciprocal Close on read.
                            clean = tokio::select! {
                                () = cancel.cancelled() => false,
                                res = tokio::time::timeout(WS_OP_TIMEOUT, write.flush()) => matches!(res, Ok(Ok(()))),
                            };
                        }
                        let (code, reason) = frame.map_or((1005, String::new()), |f| {
                            (f.code.into(), f.reason.to_string())
                        });
                        drop(read);
                        drop(write);
                        let _ = evt_tx.send(WsEvent::Closed {
                            code,
                            reason,
                            was_clean: clean,
                            failed: !clean,
                        });
                        return;
                    }
                    Some(Ok(tungstenite::Message::Text(text))) if !close_sent => {
                        if evt_tx.send(WsEvent::TextMessage(text.to_string())).is_err() {
                            return;
                        }
                    }
                    Some(Ok(tungstenite::Message::Binary(data))) if !close_sent => {
                        if evt_tx.send(WsEvent::BinaryMessage(data.to_vec())).is_err() {
                            return;
                        }
                    }
                    Some(Ok(_)) => {}
                    Some(Err(_)) | None => {
                        send_abnormal_close(&evt_tx);
                        return;
                    }
                }
            }
            cmd = cmd_rx.recv(), if cmd_rx_open => {
                let command = cmd.unwrap_or_else(|| {
                    cmd_rx_open = false;
                    WsCommand::Close(Some(1001), "going away".into())
                });
                if close_sent {
                    continue;
                }
                match command {
                    WsCommand::SendText(text) => {
                        let msg = tungstenite::Message::Text(text.into());
                        match send_frame(&mut write, msg, &evt_tx, &cancel).await {
                            SendFrameOutcome::Ok => {}
                            SendFrameOutcome::SendErr | SendFrameOutcome::Cancelled => return,
                        }
                    }
                    WsCommand::SendBinary(data) => {
                        let msg = tungstenite::Message::Binary(data.into());
                        match send_frame(&mut write, msg, &evt_tx, &cancel).await {
                            SendFrameOutcome::Ok => {}
                            SendFrameOutcome::SendErr | SendFrameOutcome::Cancelled => return,
                        }
                    }
                    WsCommand::Close(code, reason) => {
                        if send_close_frame(&mut write, code, reason, &cancel).await {
                            send_abnormal_close(&evt_tx);
                            return;
                        }
                        close_sent = true;
                        close_sent_at = tokio::time::Instant::now();
                        let _ = evt_tx.send(WsEvent::ClosingHandshakeStarted);
                    }
                }
            }
        }
    }
}
