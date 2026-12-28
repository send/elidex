//! Run the established command loop with a paused clock and controlled peer.
use crate::broker::NetworkHandle;
use tokio_tungstenite::tungstenite::Message;

impl NetworkHandle {
    /// Stop the first write until the caller has queued close and a later send.
    pub fn exercise_write(&self, id: u64, stalled: bool, silent: bool, close: impl FnOnce()) {
        let (port, end) = self.take_socket(id);
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .unwrap();
        rt.block_on(async {
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
            let (entered, waiting) = tokio::sync::oneshot::channel();
            let (release, go) = tokio::sync::oneshot::channel();
            let write = Box::pin(futures_util::sink::unfold(
                Some((entered, go)),
                move |gate, item: Message| {
                    let tx = tx.clone();
                    async move {
                        if let Some((entered, go)) = gate {
                            assert_eq!(item, Message::Text("abc".into()));
                            entered.send(()).unwrap();
                            go.await.unwrap();
                        }
                        tx.send(item).unwrap();
                        Ok::<_, tokio_tungstenite::tungstenite::Error>(None)
                    }
                },
            ));
            let (reply, peer) = tokio::sync::oneshot::channel();
            let read = Box::pin(futures_util::stream::once(async {
                Ok(peer.await.unwrap())
            }));
            let worker =
                super::io_loop::established(write, read, port.rx, end, crate::CancelHandle::new());
            let script = async {
                waiting.await.unwrap();
                close();
                assert!(rx.is_empty());
                if stalled {
                    tokio::time::advance(super::WS_OP_TIMEOUT).await;
                    assert!(rx.recv().await.is_none());
                    return;
                }
                release.send(()).unwrap();
                assert_eq!(rx.recv().await.unwrap(), Message::Text("abc".into()));
                assert_eq!(rx.recv().await.unwrap(), Message::Close(None));
                if silent {
                    tokio::time::advance(std::time::Duration::from_secs(30)).await;
                } else {
                    reply.send(Message::Close(None)).unwrap();
                }
                assert!(rx.recv().await.is_none());
            };
            tokio::time::timeout(std::time::Duration::from_secs(65), async {
                tokio::join!(worker, script)
            })
            .await
            .unwrap();
        });
    }
}

pub(crate) fn read_close(
    port: super::WsCommandPort,
    mut end: Box<crate::broker::realtime::Completion>,
    install: impl FnOnce(super::WsHandle),
) -> Option<u16> {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::{tungstenite::protocol::Role, WebSocketStream};
    let event_rx = end.attach();
    let cancel = crate::CancelHandle::new();
    install(super::WsHandle {
        id: super::WsId::next(),
        command_tx: port.tx,
        event_rx,
        thread: None,
        cancel: cancel.clone(),
    });
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            let (local, remote) = tokio::io::duplex(4096);
            let (write, read) = WebSocketStream::from_raw_socket(local, Role::Client, None)
                .await
                .split();
            let mut peer = WebSocketStream::from_raw_socket(remote, Role::Server, None).await;
            let worker = super::io_loop::established(write, read, port.rx, end, cancel);
            let observe = async {
                let Message::Close(frame) = peer.next().await.unwrap().unwrap() else {
                    panic!("missing Close")
                };
                let _ = peer.flush().await;
                frame.map(|f| u16::from(f.code))
            };
            tokio::time::timeout(std::time::Duration::from_secs(3), async {
                tokio::join!(worker, observe).1
            })
            .await
            .unwrap()
        })
}
