//! Loopback responses for tests of HTTP content coding consumers.
use std::io::{BufRead, BufReader, Write};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

/// A peer whose outstanding accept stops when the test finishes or unwinds.
pub struct Peer {
    stop: mpsc::Sender<()>,
    task: JoinHandle<()>,
}

impl Peer {
    /// Report peer assertions, including a missing request.
    pub fn join(self) -> std::thread::Result<()> {
        drop(self.stop);
        self.task.join()
    }
}

/// Encode the body separately so tests can inspect its wire length or corrupt its CRC.
#[must_use]
pub fn gzip(data: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

/// Serve (path without leading slash, MIME type, encoded body) in order.
/// Join the peer to propagate assertions about the requests.
pub fn serve_gzip(responses: Vec<(&'static str, &'static str, Vec<u8>)>) -> (url::Url, Peer) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = url::Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    listener.set_nonblocking(true).unwrap();
    let (stop, stopped) = mpsc::channel();
    let task = std::thread::spawn(move || {
        for (path, mime, body) in responses {
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        // Only a disconnected sender ends the wait. The interval
                        // controls polling frequency, not the test verdict.
                        if matches!(
                            stopped.recv_timeout(Duration::from_millis(2)),
                            Err(mpsc::RecvTimeoutError::Disconnected)
                        ) {
                            panic!("missing GET /{path}");
                        }
                    }
                    Err(e) => panic!("accept /{path}: {e}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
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
    (base, Peer { stop, task })
}

#[cfg(test)]
mod tests {
    #[test]
    fn joining_without_the_expected_request_reports_failure() {
        let (_, peer) = super::serve_gzip(vec![("missing", "text/plain", super::gzip(b"x"))]);
        let error = peer.join().unwrap_err();
        assert_eq!(
            error.downcast_ref::<String>().map(String::as_str),
            Some("missing GET /missing")
        );
    }
}
