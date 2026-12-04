use super::*;

// A one-byte reader forces every CRLF pair to span two reads.
async fn messages(bytes: &[u8], capacity: usize) -> Vec<(String, String)> {
    read_messages(tokio::io::BufReader::with_capacity(capacity, bytes)).await
}

async fn read_messages(mut reader: impl tokio::io::AsyncBufRead + Unpin) -> Vec<(String, String)> {
    let (_commands, cmd_rx) = crossbeam_channel::unbounded();
    let (evt_tx, events) = crossbeam_channel::unbounded();
    assert!(
        read_response(
            &mut reader,
            &mut SseParserState::new(None),
            &cmd_rx,
            &evt_tx,
            &CancelHandle::new(),
        )
        .await
    );
    events
        .try_iter()
        .map(|event| match event {
            SseEvent::Event {
                event_type, data, ..
            } => (event_type, data),
            other => panic!("unexpected event {other:?}"),
        })
        .collect()
}

#[tokio::test]
async fn cr_then_crlf_completes_a_named_event() {
    assert_eq!(
        messages(b"event: notify\ndata: done\r\r\n", 64).await,
        [("notify".into(), "done".into())]
    );
    assert!(messages(b"event: notify\ndata: done\r\n", 64)
        .await
        .is_empty());
}

#[tokio::test]
async fn cr_only_lines_complete_an_event() {
    assert_eq!(
        messages(b"data: done\r\r", 64).await,
        [("message".into(), "done".into())]
    );
    assert!(messages(b"data: done\r", 64).await.is_empty());
}

#[tokio::test]
async fn split_crlf_counts_as_one_delimiter() {
    assert_eq!(
        messages(b"data: first\r\ndata: second\r\r\n", 1).await,
        [("message".into(), "first\nsecond".into())]
    );
    assert!(messages(b"data: partial\r\n", 1).await.is_empty());
}

#[tokio::test]
async fn cr_delivers_before_the_open_stream_receives_more_bytes() {
    use tokio::io::AsyncWriteExt;

    let (mut writer, socket) = tokio::io::duplex(64);
    writer.write_all(b"data: live\r\r").await.unwrap();
    let mut reader = tokio::io::BufReader::new(socket);
    let (_commands, cmd_rx) = crossbeam_channel::unbounded();
    let (evt_tx, events) = crossbeam_channel::unbounded();
    let mut parser = SseParserState::new(None);
    let cancel = CancelHandle::new();
    let mut read = std::pin::pin!(read_response(
        &mut reader,
        &mut parser,
        &cmd_rx,
        &evt_tx,
        &cancel
    ));

    // Poll until the reader needs more bytes, while the write half is still open.
    let status = std::future::poll_fn(|cx| {
        std::task::Poll::Ready(std::future::Future::poll(read.as_mut(), cx))
    })
    .await;
    assert!(status.is_pending());
    assert!(matches!(events.try_recv(), Ok(SseEvent::Event { data, .. }) if data == "live"));
}

#[tokio::test]
async fn skips_an_oversized_line_without_dispatching_the_pending_block() {
    let mut stream = b"data: kept\rdata: ".to_vec();
    stream.resize(stream.len() + MAX_SSE_LINE_SIZE, b'x');
    stream.extend_from_slice(b"\r\ndata: tail\r\r");
    assert_eq!(
        messages(&stream, 1024).await,
        [("message".into(), "kept\ntail".into())]
    );
}

#[tokio::test]
async fn split_utf8_and_initial_bom_are_decoded_after_framing() {
    assert_eq!(
        messages("\u{feff}data: 雪\r\n\r\n".as_bytes(), 1).await,
        [("message".into(), "雪".into())]
    );
}

#[tokio::test]
async fn initial_bom_does_not_count_toward_the_line_limit() {
    let mut counts = Vec::new();
    for prefix in ["", "\u{feff}"] {
        for size in [MAX_SSE_LINE_SIZE, MAX_SSE_LINE_SIZE + 1] {
            let mut stream = prefix.as_bytes().to_vec();
            stream.extend_from_slice(b"data:");
            stream.resize(prefix.len() + size, b'x');
            stream.extend_from_slice(b"\r\n\r\n");
            // Split the BOM without forcing tiny reads of the 1 MiB payload.
            let (first, rest) = stream.split_at(2);
            let events = read_messages(tokio::io::AsyncReadExt::chain(first, rest)).await;
            for (name, data) in &events {
                assert_eq!(name, "message");
                assert_eq!(data.len(), size - b"data:".len());
            }
            counts.push(events.len());
        }
    }
    assert_eq!(counts, [1, 0, 1, 0]);
}
