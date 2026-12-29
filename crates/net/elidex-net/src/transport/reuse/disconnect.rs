//! HTTP/1.1 keep-alive disconnects at distinct points in the exchange.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Close {
    AfterResponse,
    AfterCheckin,
    AfterRequest,
    DuringResponse,
}

pub(super) async fn run(method: &str, close: Close) {
    let (transport, peer, mut request) = setup().await;
    let retry = method == "GET" && close != Close::DuringResponse;
    let stage = std::cell::Cell::new("initial accept");
    let case = format!("{method} {close:?}");
    let ((), _peer) = tokio::time::timeout(Duration::from_secs(8), async {
        // Check each send inside its own future. Otherwise join! can
        // conceal a client error while the server waits for accept().
        let initial = async {
            let response = transport
                .send(&request, None)
                .await
                .unwrap_or_else(|e| panic!("{case} initial send at {}: {e:?}", stage.get()));
            assert_eq!(response.status, 200, "{case}");
        };
        let respond = async {
            let (mut first, _) = peer.accept().await.unwrap();
            stage.set("initial request");
            head(&mut first).await;
            stage.set("initial response");
            first.write_all(OK).await.unwrap();
            // Immediate EOF may prevent check-in altogether.
            stage.set("initial completion");
            (close != Close::AfterResponse).then_some(first)
        };
        let ((), mut socket) = tokio::join!(initial, respond);
        if close != Close::AfterResponse {
            assert!(!transport.pool.is_empty(), "{case}");
        }
        if close == Close::AfterCheckin {
            drop(socket.take());
        }
        request.method = method.into();
        stage.set("second request");
        let client = async {
            let result = transport.send(&request, None).await;
            if retry {
                let response = result
                    .unwrap_or_else(|e| panic!("{case} second send at {}: {e:?}", stage.get()));
                assert_eq!(response.status, 200, "{case}");
            } else {
                assert_eq!(result.unwrap_err().kind, NetErrorKind::Other, "{case}");
            }
        };
        let server = async {
            if let Some(mut first) = socket {
                assert!(
                    head(&mut first).await.starts_with(method.as_bytes()),
                    "{case}"
                );
                if close == Close::DuringResponse {
                    stage.set("partial response");
                    first.write_all(b"HTTP/1.1 ").await.unwrap();
                }
            }
            if retry {
                stage.set("retry accept");
                let (mut next, _) = peer.accept().await.unwrap();
                stage.set("retry request");
                let request = String::from_utf8(head(&mut next).await).unwrap();
                assert!(request.starts_with("GET "), "{case}");
                let encodings = request
                    .lines()
                    .filter_map(|line| line.split_once(':'))
                    .filter(|(name, _)| name.eq_ignore_ascii_case("accept-encoding"))
                    .map(|(_, value)| value.trim())
                    .collect::<Vec<_>>();
                assert_eq!(encodings, ["gzip, deflate"], "{case}");
                stage.set("retry response");
                next.write_all(OK).await.unwrap();
                stage.set("retry completion");
                return Some(next);
            }
            stage.set("disconnect completion");
            None
        };
        tokio::join!(client, server)
    })
    .await
    .unwrap_or_else(|_| panic!("{case} timed out at {}", stage.get()));
    if !retry {
        assert!(
            tokio::time::timeout(Duration::from_millis(20), peer.accept())
                .await
                .is_err(),
            "{case}"
        );
    }
}
