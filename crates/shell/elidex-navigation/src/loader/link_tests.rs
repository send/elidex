use super::*;
use elidex_net::{broker::spawn_network_process, NetClient, NetClientConfig, TransportConfig};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

fn link(handle: &NetworkHandle, url: &url::Url, origin: &SecurityOrigin, attr: &str) -> bool {
    let html = format!("<!doctype html><link id=l rel=stylesheet {attr} href='{url}'>");
    let response = DocumentResponse {
        status: 200,
        url: url.join("/page").unwrap(),
        redirected: false,
        headers: vec![("Content-Type".into(), "text/html".into())],
        body: html.into(),
    };
    let page = publish_document(
        response.accept(Embedding::TopLevel).unwrap().unwrap(),
        handle,
        SandboxingFlagSet::unsandboxed(),
        origin,
        crate::AsyncScriptFetch::BeforePublication,
    );
    let owner = page.dom.find_by_id(page.document, "l").unwrap();
    let attached = page.dom.world().satisfies::<&LinkStylesheet>(owner);
    assert_eq!(page.stylesheet_completions.len(), 1);
    assert_eq!(page.stylesheet_completions[0].loaded, attached);
    attached
}

#[test]
fn link_requests_follow_the_crossorigin_attribute() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base: url::Url = format!("http://{}/", listener.local_addr().unwrap())
        .parse()
        .unwrap();
    let process = spawn_network_process(NetClient::with_config(NetClientConfig {
        transport: TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        },
        ..Default::default()
    }));
    let (_root, handle) = process.create_root();
    let same = SecurityOrigin::from_url(&base);
    let other = SecurityOrigin::from_url(&url::Url::parse("http://example.test/").unwrap());
    let opaque = SecurityOrigin::opaque();
    let cases = [
        (&same, "crossorigin", "same", true),
        (&other, "", "plain", true),
        (&other, "crossorigin", "empty", false),
        (&other, "crossorigin=invalid", "invalid", false),
        (&other, "crossorigin=AnOnYmOuS", "star", true),
        (&other, "crossorigin=UsE-CrEdEnTiAlS", "wildcard", false),
        (&other, "crossorigin=use-credentials", "credentials", true),
        (&opaque, "crossorigin", "opaque", true),
        (&other, "crossorigin", "redirect", false),
    ];
    let count = cases.len() + 1;
    let (send, seen) = crossbeam_channel::unbounded();
    let server = std::thread::spawn(move || {
        for socket in listener.incoming().take(count) {
            let mut socket = socket.unwrap();
            let mut lines = BufReader::new(&socket).lines();
            let request = lines.next().unwrap().unwrap();
            for line in lines {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            let path = request.split_whitespace().nth(1).unwrap();
            send.send(path.to_owned()).unwrap();
            let (status, headers) = match path {
                "/star" | "/wildcard" => ("200 OK", "Access-Control-Allow-Origin: *\r\n"),
                "/credentials" => ("200 OK", "Access-Control-Allow-Origin: http://example.test\r\nAccess-Control-Allow-Credentials: true\r\n"),
                "/opaque" => ("200 OK", "Access-Control-Allow-Origin: null\r\n"),
                "/redirect" => ("302 Found", "Location: /final\r\nAccess-Control-Allow-Origin: *\r\n"),
                _ => ("200 OK", ""),
            };
            write!(socket, "HTTP/1.1 {status}\r\n{headers}Content-Type: text/css\r\nContent-Length: 3\r\nConnection: close\r\n\r\na{{}}").unwrap();
        }
    });
    for (origin, attr, path, expected) in cases {
        assert_eq!(
            link(&handle, &base.join(path).unwrap(), origin, attr),
            expected,
            "{path}"
        );
    }
    let requests: Vec<_> = seen.try_iter().collect();
    assert_eq!(requests.len(), count, "{requests:?}");
    assert_eq!(requests.last().unwrap(), "/final");
    server.join().unwrap();
}

#[test]
fn link_request_settings_use_the_document_origin() {
    use elidex_net::{
        CredentialsMode::{Include, SameOrigin},
        RequestMode::{Cors, NoCors},
    };
    let base = url::Url::parse("https://example.test/").unwrap();
    let origin = SecurityOrigin::opaque();
    for (attr, mode, credentials) in [
        ("", NoCors, Include),
        ("crossorigin", Cors, SameOrigin),
        ("crossorigin=Anonymous", Cors, SameOrigin),
        ("crossorigin=' use-credentials '", Cors, SameOrigin),
        ("crossorigin=Use-Credentials", Cors, Include),
    ] {
        let handle = NetworkHandle::mock_with_responses(Vec::new());
        assert!(!link(&handle, &base, &origin, attr));
        let requests = handle.drain_recorded_requests();
        let [request] = requests.as_slice() else {
            panic!("expected one request for {attr}")
        };
        assert_eq!(request.mode, mode, "{attr}");
        assert_eq!(request.credentials, credentials, "{attr}");
        assert_eq!(request.origin.as_ref(), Some(&origin));
    }
}
