use super::*;
use crate::{HttpTransport, Request, Response};
use futures_util::FutureExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

// Independent gzip and zlib encodings of "hello".
const GZIP: &[u8] = &[
    31, 139, 8, 0, 0, 0, 0, 0, 0, 255, 203, 72, 205, 201, 201, 7, 0, 134, 166, 16, 54, 5, 0, 0, 0,
];
const ZLIB: &[u8] = &[120, 156, 203, 72, 205, 201, 201, 7, 0, 6, 44, 2, 21];
const EMPTY: &[u8] = &[
    31, 139, 8, 0, 0, 0, 0, 0, 0, 255, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

async fn collect(name: &str, input: &[u8], width: usize, max: usize) -> Result<Body, NetError> {
    let headers = [("CoNtEnT-EnCoDiNg".into(), name.into())];
    let mut collector = Collector::new(max);
    for chunk in input.chunks(width) {
        collector
            .push(&headers, Bytes::copy_from_slice(chunk))
            .await?;
    }
    collector.finish().await
}

async fn check_splits(input: &[u8], expected: Option<&[u8]>) {
    for cut in 0..=input.len() {
        let mut sink = Collector::new(4096);
        let headers = [("content-encoding".into(), "gzip".into())];
        let result = async {
            for part in [&input[..cut], &input[cut..]] {
                sink.push(&headers, Bytes::copy_from_slice(part)).await?;
            }
            sink.finish().await
        }
        .await;
        assert_eq!(
            result.ok().as_ref().map(|b| b.bytes.as_ref()),
            expected,
            "split {cut}"
        );
    }
    let single = collect("x-Gzip", input, 1, 4096).await;
    assert_eq!(single.ok().as_ref().map(|b| b.bytes.as_ref()), expected);
}

#[tokio::test]
async fn gzip_members_validate_optional_header_crc_and_reserved_bits() {
    for header in [
        &[31, 139, 8, 2, 0, 0, 0, 0, 0, 255, 144, 201][..],
        &[
            31, 139, 8, 30, 0, 0, 0, 0, 0, 255, 2, 0, 9, 10, 97, 0, 98, 0, 166, 43,
        ],
    ] {
        for prefix in [&[][..], EMPTY] {
            let mut input = [prefix, header, &GZIP[10..]].concat();
            check_splits(&input, Some(b"hello")).await;
            input[prefix.len() + header.len() - 1] ^= 1;
            check_splits(&input, None).await;
        }
    }
    for prefix in [&[][..], GZIP] {
        for flag in [0x20, 0x40, 0x80, 0xe0] {
            let mut input = [prefix, GZIP].concat();
            input[prefix.len() + 3] |= flag;
            check_splits(&input, None).await;
        }
    }
    check_splits(&[GZIP, GZIP].concat(), Some(b"hellohello")).await;
    for index in [17, 21] {
        let mut corrupt = GZIP.to_vec();
        corrupt[index] ^= 1;
        check_splits(&corrupt, None).await;
    }
}

#[tokio::test]
async fn truncated_or_trailing_data_is_not_a_complete_response() {
    for (coding, data) in [("gzip", GZIP), ("deflate", ZLIB)] {
        for end in 1..data.len() {
            assert!(
                collect(coding, &data[..end], 1, 128).await.is_err(),
                "{coding} {end}"
            );
        }
        for width in 1..=data.len() {
            let value = collect(coding, data, width, data.len()).await.unwrap();
            assert_eq!(value.bytes, "hello");
            assert_eq!(value.encoded, data.len());
        }
        assert!(collect(coding, &[data, &[1]].concat(), 128, 128)
            .await
            .is_err());
    }
    assert!(collect("deflate", &GZIP[10..17], 1, 128).await.is_err());
    assert!(collect("gzip", EMPTY, 1, 128)
        .await
        .unwrap()
        .bytes
        .is_empty());
}

#[tokio::test]
async fn unsupported_list_is_opaque_and_known_layers_are_reversed() {
    for name in [
        "gzip,br",
        "br, gzip",
        "gzip,gzip,gzip,gzip,gzip,unknown",
        "bogus",
    ] {
        assert_eq!(
            collect(name, GZIP, 1, 64).await.unwrap().bytes.as_ref(),
            GZIP
        );
    }
    assert!(
        matches!(collect("gzip,gzip,gzip,gzip,gzip", GZIP, 1, 64).await,
        Err(e) if e.kind == NetErrorKind::ResponseTooLarge)
    );
    assert_eq!(
        collect("gzip,gzip,gzip,gzip", FOUR, 1, 4096)
            .await
            .unwrap()
            .bytes,
        "hello"
    );
    assert!(
        matches!(collect("identity",GZIP,1,GZIP.len()-1).await, Err(e) if e.kind == NetErrorKind::ResponseTooLarge)
    );
    let mut sink = Collector::new(128);
    let headers = [
        ("Content-Encoding".into(), " , x-GZIP , identity".into()),
        ("content-encoding".into(), "\tdeflate ".into()),
    ];
    let nested = NESTED;
    for byte in nested {
        sink.push(&headers, Bytes::copy_from_slice(&[*byte]))
            .await
            .unwrap();
    }
    assert_eq!(sink.finish().await.unwrap().bytes, "hello");
}

#[tokio::test]
async fn each_layer_has_the_same_absolute_limit() {
    for (name, bytes, size) in [("deflate", BOMB, 65_536), ("gzip, deflate", MIDDLE, 200)] {
        let ok = collect(name, bytes, 2, size).await.unwrap();
        assert_eq!(ok.bytes.len(), if name == "deflate" { size } else { 0 });
        assert!(
            matches!(collect(name,bytes,2,size-1).await,Err(e) if e.kind==NetErrorKind::ResponseTooLarge)
        );
    }
    let many = EMPTY.repeat(1024);
    let mut run = Box::pin(collect("gzip", &many, many.len(), many.len()));
    assert!(run.as_mut().now_or_never().is_none());
    assert!(run.await.unwrap().bytes.is_empty());
}

async fn wire(method: &str, status: u16, bytes: &[u8]) -> Result<Response, NetError> {
    let transport = HttpTransport::with_config(crate::TransportConfig::default());
    let request = Request {
        method: method.into(),
        url: "http://coding.test/".parse().unwrap(),
        ..Default::default()
    };
    let (client, mut server) = tokio::io::duplex(4096);
    transport.pool.seed_http1(&request.url, client).await;
    let peer = async {
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            head.push(server.read_u8().await.unwrap());
        }
        let header = format!(
            "HTTP/1.1 {status} Test\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        );
        server.write_all(header.as_bytes()).await.unwrap();
        if method != "HEAD" && !matches!(status, 204 | 304) {
            server.write_all(bytes).await.unwrap();
        }
    };
    let (result, ()) = tokio::join!(transport.send_with_credentials(&request, None, true), peer);
    if result.is_err() {
        assert!(transport.pool.is_empty());
    }
    result
}

#[tokio::test]
async fn original_headers_and_actual_lengths_survive_decoding() {
    for (method, status) in [("HEAD", 200), ("GET", 204), ("GET", 304)] {
        let response = wire(method, status, GZIP).await.unwrap();
        assert_eq!(
            (response.encoded_body_size(), response.decoded_body_size()),
            (0, 0)
        );
    }
    let response = wire("GET", 206, GZIP).await.unwrap();
    assert_eq!(
        (response.encoded_body_size(), response.decoded_body_size()),
        (GZIP.len(), 5)
    );
    assert!(response
        .headers
        .contains(&("content-encoding".into(), "gzip".into())));
    assert!(response
        .headers
        .contains(&("content-length".into(), GZIP.len().to_string())));
    assert_eq!(response.body, "hello");
    assert!(wire("GET", 206, &GZIP[..14]).await.is_err());
}
const NESTED: &[u8] = &[
    120, 156, 147, 239, 230, 96, 0, 131, 255, 167, 61, 206, 158, 60, 201, 206, 208, 182, 76, 192,
    140, 21, 200, 7, 0, 87, 159, 6, 162,
];
const MIDDLE: &[u8] = &[
    120, 156, 147, 239, 230, 96, 0, 131, 255, 204, 12, 48, 32, 63, 4, 197, 0, 241, 178, 17, 9,
];
const BOMB: &[u8] = &[
    120, 156, 237, 193, 1, 1, 0, 0, 0, 128, 144, 254, 175, 238, 8, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 106, 0, 15, 0, 1,
];

#[tokio::test(start_paused = true)]
async fn h2_gzip_requires_both_a_complete_member_and_end_stream() {
    for (complete, end) in [(true, true), (false, true), (true, false)] {
        let request = Request {
            method: "GET".into(),
            url: "http://coding.test/".parse().unwrap(),
            ..Default::default()
        };
        let transport = HttpTransport::default();
        let (client, server) = tokio::io::duplex(4096);
        transport.pool.seed_http2(&request.url, client).await;
        let sent = std::cell::Cell::new(false);
        let peer = async {
            let mut conn = h2::server::handshake(server).await.unwrap();
            let (request, mut reply) = conn.accept().await.unwrap().unwrap();
            let mut values = request.headers().get_all("accept-encoding").iter();
            assert_eq!(values.next().unwrap(), "gzip, deflate");
            assert!(values.next().is_none());
            let head = http::Response::builder()
                .header("content-encoding", "gzip")
                .body(())
                .unwrap();
            let mut stream = reply.send_response(head, false).unwrap();
            stream
                .send_data(Bytes::from_static(&GZIP[..18]), false)
                .unwrap();
            if complete {
                stream
                    .send_data(Bytes::from_static(&GZIP[18..]), false)
                    .unwrap();
            }
            sent.set(true);
            if end {
                let mut trailers = http::HeaderMap::new();
                trailers.insert("x-end", http::HeaderValue::from_static("yes"));
                stream.send_trailers(trailers).unwrap();
            }
            while let Some(Ok(_)) = conn.accept().await {}
            std::future::pending::<()>().await;
        };
        tokio::select! {
            () = peer => unreachable!(),
            result = transport.send_with_credentials(&request, None, true) => {
                assert!(sent.get());
                if !end {
                    assert_eq!(result.unwrap_err().kind, NetErrorKind::Timeout);
                    assert!(transport.pool.is_empty());
                } else if complete {
                    let response = result.unwrap();
                    assert_eq!(response.body, "hello");
                    assert_eq!(response.encoded_body_size(),GZIP.len());
                } else {
                    assert_eq!(result.unwrap_err().kind,NetErrorKind::Other);
                    assert!(transport.pool.is_empty());
                }
            }
        }
    }
}
const FOUR: &[u8] = &[
    31, 139, 8, 0, 0, 0, 0, 0, 0, 255, 147, 239, 230, 96, 0, 131, 255, 147, 223, 63, 75, 96, 104,
    254, 63, 249, 190, 189, 119, 66, 198, 191, 253, 119, 190, 221, 177, 153, 61, 249, 185, 94, 206,
    103, 203, 11, 202, 85, 77, 115, 15, 110, 61, 81, 176, 90, 37, 64, 142, 33, 182, 68, 238, 155,
    38, 80, 3, 0, 132, 82, 239, 10, 58, 0, 0, 0,
];

#[tokio::test(start_paused = true)]
async fn final_gzip_footer_byte_ready_at_deadline_completes_the_body() {
    check_deadline(GZIP, b"hello").await;
    // Exactly one full work quantum before the network wait.
    let member = optional_field(EMPTY, 0x10, 16_364);
    assert_eq!(member.len(), CHUNK + 1);
    check_deadline(&member, b"").await;
}

async fn check_deadline(member: &[u8], expected: &[u8]) {
    use std::time::Duration;
    use tokio::time::{advance, sleep, Instant};
    let transport = HttpTransport::default();
    let request = Request {
        method: "GET".into(),
        url: "http://coding.test/".parse().unwrap(),
        ..Default::default()
    };
    let (client, mut peer) = tokio::io::duplex(2 * CHUNK);
    transport.pool.seed_http1(&request.url, client).await;
    let mut budget = crate::pool::WaitBudget::image(Instant::now().into_std());
    let end = budget.transfer_end().unwrap();
    let mut pending = Box::pin(transport.send_observed(
        &request,
        None,
        true,
        crate::upload::Hop {
            image: Some(&mut budget),
            upload: None,
        },
    ));
    tokio::select! {
        result = &mut pending => panic!("{result:?}"),
        () = async {
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                head.push(peer.read_u8().await.unwrap());
            }
        } => {}
    }
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Encoding: gzip\r\n\r\n",
        member.len()
    );
    peer.write_all(header.as_bytes()).await.unwrap();
    peer.write_all(&member[..member.len() - 1]).await.unwrap();
    tokio::select! {
        result = &mut pending => panic!("{result:?}"),
        () = sleep(Duration::from_secs(1)) => {}
    }
    peer.write_all(&member[member.len() - 1..]).await.unwrap();
    sleep(Duration::from_secs(1)).await;
    advance(end - Instant::now()).await;
    assert_eq!(Instant::now(), end);
    assert_eq!(
        pending.now_or_never().unwrap().unwrap().body.as_ref(),
        expected
    );
    assert!(transport.pool.is_empty());
}

fn optional_field(member: &[u8], flag: u8, len: usize) -> Vec<u8> {
    let mut bytes = member[..10].to_vec();
    bytes[3] = flag;
    bytes.resize(10 + len, b'a');
    bytes.push(0);
    bytes.extend_from_slice(&member[10..]);
    bytes
}

#[tokio::test]
async fn gzip_name_and_comment_limits_exclude_the_terminator() {
    for flag in [0x08, 0x10] {
        let allowed = optional_field(GZIP, flag, 65_535);
        assert_eq!(wire("GET", 200, &allowed).await.unwrap().body, "hello");
        let rejected = optional_field(GZIP, flag, 65_536);
        assert_eq!(
            wire("GET", 200, &rejected).await.unwrap_err().kind,
            NetErrorKind::Other
        );
    }
}

#[tokio::test]
async fn reference_before_start_should_fail_but_currently_succeeds() {
    // RFC 1951 §3.2.3 and Fetch §2.2.4 require failure for distance 1
    // with no history. The inflater currently accepts three zero bytes.
    // #11-inflate-accepts-reference-before-start
    let invalid = [0x78, 0x9c, 3, 2, 0, 0, 3, 0, 1];
    let body = collect("deflate", &invalid, invalid.len(), 64)
        .await
        .unwrap();
    assert_eq!(body.bytes.as_ref(), &[0; 3]);
}

#[tokio::test(start_paused = true)]
async fn cancellation_during_expansion_releases_the_connection() {
    use tokio::time::{sleep, Duration};
    let transport = HttpTransport::default();
    let request = Request {
        method: "GET".into(),
        url: "http://coding.test/".parse().unwrap(),
        ..Default::default()
    };
    let (client, mut peer) = tokio::io::duplex(4096);
    transport.pool.seed_http1(&request.url, client).await;
    let cancel = crate::CancelHandle::new();
    let mut pending = Box::pin(transport.send_with_credentials(&request, Some(&cancel), true));
    tokio::select! {
        result = &mut pending => panic!("{result:?}"),
        () = async {
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                head.push(peer.read_u8().await.unwrap());
            }
            let header = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Encoding: deflate\r\n\r\n", BOMB.len());
            peer.write_all(header.as_bytes()).await.unwrap();
            sleep(Duration::from_secs(1)).await;
        } => {}
    }
    peer.write_all(BOMB).await.unwrap();
    sleep(Duration::from_secs(1)).await;
    assert!(pending.as_mut().now_or_never().is_none());
    assert!(!transport.pool.is_empty());
    cancel.cancel();
    assert_eq!(pending.await.unwrap_err().kind, NetErrorKind::Cancelled);
    assert!(transport.pool.is_empty());
}

#[tokio::test]
async fn ready_frames_share_work_until_the_network_suspends() {
    let member = optional_field(EMPTY, 0x10, CHUNK - EMPTY.len());
    let headers = [("content-encoding".into(), "gzip".into())];
    for suspended in [false, true] {
        let mut collector = Collector::new(member.len());
        for part in member[..CHUNK].chunks(CHUNK / 2) {
            collector
                .push(&headers, Bytes::copy_from_slice(part))
                .await
                .unwrap();
        }
        if suspended {
            collector.network_pending();
        }
        let mut last = Box::pin(collector.push(&headers, Bytes::copy_from_slice(&member[CHUNK..])));
        if !suspended {
            assert!(last.as_mut().now_or_never().is_none());
        }
        last.now_or_never().unwrap().unwrap();
        assert!(collector.finish().await.unwrap().bytes.is_empty());
    }
}

#[tokio::test]
async fn final_allocation_respects_the_body_limit() {
    let max = 2 * CHUNK + 1;
    let mut collector = Collector::new(max);
    collector
        .push(&[], Bytes::from(vec![0; max]))
        .await
        .unwrap();
    assert_eq!(collector.sink.data.len(), max);
    assert!(collector.sink.data.capacity() <= max);
}
