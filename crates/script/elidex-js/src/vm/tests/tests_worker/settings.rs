//! HTML §10.2.6.2, set up a worker environment settings object.
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::time::{Duration, Instant};

use elidex_net::broker::{spawn_network_process, NetworkHandle};
use elidex_plugin::{EngineMode, SecurityOrigin};
use url::Url;

use super::super::tests_worker_parent::{pump_until, with_main_vm};
use super::{
    bind_worker_vm, eval_str_on, outside_origin, run_worker, spawn_worker, with_service_worker_vm,
    CredentialsMode, EcsDom, SessionCore, Vm, WorkerSettings, WorkerToParent,
};

const LIMIT: Duration = Duration::from_secs(10);

fn check_settings(script: &str, outside: &SecurityOrigin) -> SecurityOrigin {
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let url = Url::parse(script).unwrap();
    let settings = WorkerSettings::new(url.clone(), outside);
    let expected = settings.origin.clone();
    let mut vm = Vm::new_worker_with_origin(
        String::new(),
        settings.script_url,
        settings.origin,
        true,
        CredentialsMode::SameOrigin,
        EngineMode::BrowserCompat,
    );
    assert_eq!(
        vm.host_data().unwrap().document_origin_override(),
        Some(&expected)
    );
    let net = Rc::new(NetworkHandle::mock_with_responses(vec![]));
    vm.install_network_handle(net.clone());
    // SAFETY: session and dom outlive vm and are accessed only through vm.
    unsafe { bind_worker_vm(&mut vm, &mut session, &mut dom, doc) };
    assert_eq!(vm.inner.api_base_url(), url);
    assert_eq!(vm.inner.document_origin(), expected);
    assert_eq!(eval_str_on(&mut vm, "self.origin"), expected.serialize());
    vm.eval("fetch('https://example.com/test').catch(() => {});")
        .unwrap();
    let requests = net.drain_recorded_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].origin.as_ref(), Some(&expected));
    assert_eq!(vm.inner.document_origin(), expected);
    expected
}

#[test]
fn dedicated_worker_uses_outside_settings_and_fresh_data_origins() {
    let outside = outside_origin();
    assert_eq!(
        check_settings("https://scripts.example.org/main.js", &outside),
        outside
    );
    let data = "data:text/javascript,void(0)";
    let first = check_settings(data, &outside);
    assert_eq!(first.serialize(), "null");
    assert_ne!(first, check_settings(data, &outside));
}

#[test]
fn service_worker_uses_navigation_base() {
    with_service_worker_vm(|vm| {
        let base = Url::parse("https://example.com/scripts/current.js").unwrap();
        vm.inner.navigation.current_url = base.clone();
        assert_eq!(vm.inner.api_base_url(), base);
    });
}

fn test_network() -> elidex_net::broker::NetworkProcessHandle {
    use elidex_net::{NetClient, NetClientConfig, TransportConfig};
    spawn_network_process(NetClient::with_config(NetClientConfig {
        transport: TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        },
        ..Default::default()
    }))
}

fn server() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    (listener, origin)
}

fn receive(listener: &TcpListener, target: &str) -> (TcpStream, Vec<String>) {
    let deadline = Instant::now() + LIMIT;
    let mut stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(e) if e.kind() == ErrorKind::WouldBlock && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5))
            }
            Err(e) => panic!("{target}: {e}"),
        }
    };
    stream.set_nonblocking(false).unwrap();
    stream.set_read_timeout(Some(LIMIT)).unwrap();
    stream.set_write_timeout(Some(LIMIT)).unwrap();
    let mut lines = BufReader::new(&mut stream).lines().map(Result::unwrap);
    assert_eq!(lines.next().unwrap(), format!("{target} HTTP/1.1"));
    let headers = lines
        .take_while(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase())
        .collect();
    (stream, headers)
}

fn respond(mut stream: TcpStream, body: &str) {
    write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/javascript\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
}

#[test]
fn dedicated_worker_fetch_uses_script_directory_and_settings_origin() {
    let (local, origin) = server();
    let (remote, other) = server();
    let np = test_network();
    let page = Url::parse(&format!("{origin}/page/index.html")).unwrap();
    np.cookie_jar()
        .set_cookie_from_script(&page, "worker=yes; Path=/");
    with_main_vm(|vm| {
        vm.inner.navigation.current_url = page;
        vm.install_network_handle(Rc::new(np.create_renderer_handle()));
        for (arg, listener, path, cookie, result) in [
            ("'item'".to_owned(), &local, "/scripts/item", true, "ok"),
            (
                format!("'{origin}/scripts/item'"),
                &local,
                "/scripts/item",
                true,
                "ok",
            ),
            (
                "'/omit',{credentials:'omit'}".to_owned(),
                &local,
                "/omit",
                false,
                "ok",
            ),
            (
                format!("'{other}/cross'"),
                &remote,
                "/cross",
                false,
                "rejected",
            ),
        ] {
            vm.eval("globalThis.got = null; globalThis.w = new Worker('/scripts/main.js'); w.onmessage = e => { globalThis.got = e.data; };").unwrap();
            let (stream, _) = receive(&local, "GET /scripts/main.js");
            respond(stream, &format!("fetch({arg}).then(r => r.text()).then(s => postMessage(s), () => postMessage('rejected'));"));
            let (stream, headers) = receive(listener, &format!("GET {path}"));
            respond(stream, "ok");
            assert_eq!(
                headers.iter().any(|s| s == "cookie: worker=yes"),
                cookie,
                "{arg} {headers:?}"
            );
            assert!(pump_until(vm, "got !== null", LIMIT), "{arg}");
            assert_eq!(eval_str_on(vm, "got"), result, "{arg}");
            vm.eval("w.terminate()").unwrap();
        }

        vm.eval(&format!(r#"globalThis.got = null;
            globalThis.w = new Worker("data:text/javascript,fetch('item').then(()=>postMessage('relative'),()=>fetch('{origin}/absolute').then(()=>postMessage('absolute'),()=>postMessage(self.origin)))");
            w.onmessage = e => {{ globalThis.got = e.data; }};"#)).unwrap();
        let (stream, headers) = receive(&local, "GET /absolute");
        respond(stream, "ok");
        assert!(headers.iter().any(|s| s == "origin: null"), "{headers:?}");
        assert!(!headers.iter().any(|s| s.starts_with("cookie:")));
        assert!(pump_until(vm, "got !== null", LIMIT));
        assert_eq!(eval_str_on(vm, "got"), "null");
        vm.eval("w.terminate()").unwrap();
    });
    np.shutdown();
}

#[test]
fn termination_during_script_fetch_precedes_first_evaluation() {
    for terminate in [false, true] {
        let (listener, origin) = server();
        let script = Url::parse(&format!("{origin}/main.js")).unwrap();
        let outside = SecurityOrigin::from_url(&script);
        let np = test_network();
        let network = np.create_renderer_handle().create_sibling_handle();
        let (done, finished) = std::sync::mpsc::channel();
        let mut worker = spawn_worker(String::new(), move |ch, closing| {
            run_worker(
                script,
                outside,
                String::new(),
                true,
                CredentialsMode::SameOrigin,
                Some(network),
                EngineMode::BrowserCompat,
                &ch,
                closing,
            );
            done.send(()).unwrap();
        });
        let (stream, _) = receive(&listener, "GET /main.js");
        if terminate {
            worker.terminate();
        }
        respond(
            stream,
            "fetch('start',{method:'POST'}).then(() => close()); postMessage('started');",
        );
        if !terminate {
            respond(receive(&listener, "POST /start").0, "ok");
        }
        finished.recv_timeout(LIMIT).unwrap();
        if !terminate {
            assert!(matches!(
                worker.try_recv(),
                Ok(WorkerToParent::PostMessage { .. })
            ));
        }
        assert!(matches!(worker.try_recv(), Ok(WorkerToParent::Closed)));
        drop(worker);
        np.shutdown();
        assert_eq!(listener.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
    }
}
