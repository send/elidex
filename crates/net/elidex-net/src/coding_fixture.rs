//! Loopback responses for tests of HTTP content coding consumers.
use std::io::{BufRead, BufReader, Write};
use std::thread::JoinHandle;

/// Encode the body separately so tests can inspect its wire length or corrupt its CRC.
#[must_use]
pub fn gzip(data: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

/// Serve (path without leading slash, MIME type, encoded body) in order.
/// Join the peer to propagate assertions about the requests.
pub fn serve_gzip(
    responses: Vec<(&'static str, &'static str, Vec<u8>)>,
) -> (url::Url, JoinHandle<()>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = url::Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let peer = std::thread::spawn(move || {
        for (path, mime, body) in responses {
            let (mut socket, _) = listener.accept().unwrap();
            let mut lines = BufReader::new(&socket).lines().map(Result::unwrap);
            assert_eq!(lines.next().unwrap(), format!("GET /{path} HTTP/1.1"));
            let values = lines
                .take_while(|s| !s.is_empty())
                .filter_map(|s| {
                    let (k, v) = s.split_once(':')?;
                    k.eq_ignore_ascii_case("accept-encoding")
                        .then(|| v.trim().to_owned())
                })
                .collect::<Vec<_>>();
            assert_eq!(values, ["gzip, deflate"]);
            write!(socket, "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: {mime}\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: http://example.com\r\n\r\n", body.len()).unwrap();
            socket.write_all(&body).unwrap();
        }
    });
    (base, peer)
}
