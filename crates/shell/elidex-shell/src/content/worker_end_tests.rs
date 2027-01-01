//! `terminate()` and a navigation end a dedicated worker also while its tasks keep queueing
//! tasks (HTML §10.2.4 terminate a worker, steps 1 and 2).

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use elidex_net::broker::{spawn_network_process, NetworkProcessHandle};

use super::event_loop::pump_turn;
use super::navigation::{handle_navigate, HistoryCursorOp};
use super::test_support::{build_test_content_state_with_network, eval, url};
use super::ContentState;
use crate::net_test_support::client;

type Log = Arc<Mutex<Vec<String>>>;

fn turns(state: &mut ContentState, count: usize) {
    for _ in 0..count {
        assert!(pump_turn(state).is_continue());
    }
}

/// Log each request and optionally serve a test resource by request line.
fn serve(log: &Log, resource: fn(&str) -> (&'static str, &'static str)) -> url::Url {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/", listener.local_addr().unwrap());
    let log = Arc::clone(log);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let Some(Ok(request)) = lines.next() else {
                continue;
            };
            let mut record = request.clone();
            for line in lines.map_while(Result::ok).take_while(|s| !s.is_empty()) {
                record.push('\n');
                record.push_str(&line.to_ascii_lowercase());
            }
            let (mime, body) = resource(&request);
            let (status, extra) = match request.split_ascii_whitespace().nth(1) {
                Some("/page/value") => ("200 OK", "set-cookie: cs=present; Path=/\r\n".to_owned()),
                Some("/scripts/value" | "/scripts/main.js") => ("200 OK", String::new()),
                Some("/direct" | "/final") => (
                    "401 Unauthorized",
                    "www-authenticate: Basic realm=\"test\"\r\n".to_owned(),
                ),
                Some("/redirect") => (
                    "302 Found",
                    format!(
                        "location: http://hidden:secret@{}/final#fragment\r\n",
                        stream.local_addr().unwrap()
                    ),
                ),
                _ => ("200 OK", "access-control-allow-origin: *\r\n".to_owned()),
            };
            log.lock().unwrap().push(record);
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\n{extra}content-type: {mime}\r\ncontent-length: {}\r\n\
                 connection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    url(&address)
}

fn requests(log: &Log, path: &str) -> usize {
    let line = format!("GET /{path} ");
    let log = log.lock().unwrap();
    log.iter().filter(|l| l.starts_with(&line)).count()
}

/// The worker's transaction commits, then it pings from a timer.
const IDLE_WORKER: &str = "const s = t.objectStore('s');
    s.put('two', 1);
    t.oncomplete = () => { setInterval(() => ping('ping'), 50); };";

/// The worker's transaction always has a request that waits, and each pings. It gives up
/// after 40 s, so that no thread spins for ever.
const BUSY_WORKER: &str = "const s = t.objectStore('s');
    const end = Date.now() + 40000;
    let last = 0;
    const again = () => {
        if (Date.now() - last > 50) { last = Date.now(); ping('ping'); }
        if (Date.now() < end) s.get(1).onsuccess = again;
    };
    s.put('two', 1).onsuccess = again;";

/// Starts a worker that opens a database and then runs `body` with a readwrite transaction
/// `t`, ends it by `terminate()` or a navigation, and returns whether its pings stopped.
fn end_worker(body: &str, navigation: bool) -> bool {
    let log = Log::default();
    let server = serve(&log, |_| ("text/html", ""));
    let process: NetworkProcessHandle = spawn_network_process(client(true));
    let (mut state, _browser) = build_test_content_state_with_network(
        "<body></body>",
        server.clone(),
        &process.create_renderer_handle(),
    );
    state.nav_controller.push(server.clone());
    let body = body.replace('\n', " ");
    eval(
        &mut state.pipeline,
        &format!(
            "globalThis.worker = new Worker(`data:text/javascript,
                 const ping = (p) => {{ fetch('{server}' + p).catch(() => {{}}); }};
                 const r = indexedDB.open('d', 1);
                 r.onupgradeneeded = () => r.result.createObjectStore('s');
                 r.onsuccess = () => {{
                     const t = r.result.transaction('s', 'readwrite');
                     {body}
                 }};`);"
        ),
    );
    // The worker runs and its connection is open.
    let deadline = Instant::now() + Duration::from_secs(20);
    while requests(&log, "ping") < 3 {
        turns(&mut state, 1);
        assert!(
            Instant::now() < deadline,
            "the worker runs: {:?}",
            log.lock().unwrap()
        );
    }
    if navigation {
        let next = server.join("next").unwrap();
        assert!(handle_navigate(
            &mut state,
            &next,
            HistoryCursorOp::Push,
            None
        ));
    } else {
        eval(&mut state.pipeline, "worker.terminate();");
    }

    // Ended: no ping for 500 ms, within 5 s.
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        turns(&mut state, 1);
        let count = requests(&log, "ping");
        std::thread::sleep(Duration::from_millis(500));
        if requests(&log, "ping") == count {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
    }
}

/// Controls: a worker whose task queue runs empty between turns ends.
#[test]
fn control_terminate_ends_an_idle_worker() {
    assert!(end_worker(IDLE_WORKER, false));
}

#[test]
fn control_navigation_ends_an_idle_worker() {
    assert!(end_worker(IDLE_WORKER, true));
}

#[test]
fn terminate_ends_a_worker_with_an_open_transaction() {
    assert!(end_worker(BUSY_WORKER, false));
}

#[test]
fn navigation_ends_a_worker_with_an_open_transaction() {
    assert!(end_worker(BUSY_WORKER, true));
}

/// Both event loops must deliver a relative request against their own base URL.
#[test]
fn xhr_in_a_page_and_its_dedicated_worker() {
    use super::test_support::probe_body_attr;
    let log = Log::default();
    let server = serve(&log, |line| match line.split_ascii_whitespace().nth(1) {
        Some("/scripts/main.js") => (
            "text/javascript",
            r#"
            const xhr = new XMLHttpRequest();
            xhr.onload = () => postMessage(xhr.responseText);
            xhr.open("GET","value");
            xhr.send();
        "#,
        ),
        Some("/scripts/value") => ("text/plain", "worker"),
        Some("/page/value") => ("text/plain", "window"),
        _ => ("text/plain", "unexpected"),
    });
    let process = spawn_network_process(client(true));
    let (mut state, _browser) = build_test_content_state_with_network(
        "<body></body>",
        server.join("page/index.html").unwrap(),
        &process.create_renderer_handle(),
    );
    eval(
        &mut state.pipeline,
        r#"
        const post=new XMLHttpRequest();
        let starts=0;
        post.onloadstart=()=>starts++;
        post.onload=()=>document.body.setAttribute("data-post",String(starts));
        post.open("POST","retry");
        post.setRequestHeader("X-Retry","kept");
        const xml=new DOMParser().parseFromString("<root/>","application/xml");
        try { post.send(xml); }
        catch(e) {
            if(e.name==="NotSupportedError" && post.readyState===1 && starts===0)
                document.body.setAttribute("data-unsupported","yes");
        }
        post.send(document);
        globalThis.xhr = new XMLHttpRequest();
        xhr.onload = () => {
            document.body.setAttribute("data-page",xhr.responseText);
            globalThis.worker = new Worker("../scripts/main.js");
            worker.onmessage = e => document.body.setAttribute("data-worker",e.data);
        };
        xhr.open("GET","value");
        xhr.send(document);
    "#,
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    while probe_body_attr(&state.pipeline, "data-worker").as_deref() != Some("worker")
        || probe_body_attr(&state.pipeline, "data-post").is_none()
        || probe_body_attr(&state.pipeline, "data-page").as_deref() != Some("window")
    {
        turns(&mut state, 1);
        assert!(
            Instant::now() < deadline,
            "requests: {:?}",
            log.lock().unwrap()
        );
    }
    eval(&mut state.pipeline, "worker.terminate()");
    assert_eq!(
        probe_body_attr(&state.pipeline, "data-unsupported").as_deref(),
        Some("yes")
    );
    assert_eq!(
        probe_body_attr(&state.pipeline, "data-post").as_deref(),
        Some("1")
    );
    {
        let records = log.lock().unwrap();
        let posts: Vec<_> = records.iter().filter(|s| s.starts_with("POST ")).collect();
        assert_eq!(posts.len(), 1);
        assert!(posts[0].starts_with("POST /page/retry "));
        assert!(posts[0].lines().any(|s| s == "x-retry: kept"));
        assert!(posts[0]
            .lines()
            .any(|s| s == "content-type: text/html;charset=utf-8"));
    }
    assert_eq!(requests(&log, "scripts/value"), 1);
    assert_eq!(requests(&log, "page/value"), 1);
    let records = log.lock().unwrap();
    let wire = records
        .iter()
        .find(|s| s.starts_with("GET /scripts/value "))
        .unwrap();
    assert!(wire.lines().any(|s| s == "cookie: cs=present"), "{wire}");
}

#[test]
fn xhr_challenge_after_direct_and_redirected_requests() {
    use super::test_support::probe_body_attr;
    let log = Log::default();
    let server = serve(&log, |_| ("text/plain", "challenge"));
    let process = spawn_network_process(client(true));
    let (mut state, _browser) = build_test_content_state_with_network(
        "<body></body>",
        server.clone(),
        &process.create_renderer_handle(),
    );
    eval(
        &mut state.pipeline,
        &format!(
            r#"
        function probe(path,expected){{
            const x=new XMLHttpRequest();
            x.onload=()=>document.body.setAttribute("data-"+path,x.status+" "+x.responseURL);
            if(path==="direct") x.open("GET","{server}direct#fragment",true,"hidden","secret");
            else x.open("GET","{credentialed}redirect");
            x.send();
        }}
        probe("direct");probe("redirect");
    "#,
            credentialed = server.as_str().replace("http://", "http://hidden:secret@")
        ),
    );
    let end = Instant::now() + Duration::from_secs(20);
    for (name, path) in [("data-direct", "direct"), ("data-redirect", "final")] {
        while probe_body_attr(&state.pipeline, name).is_none() {
            turns(&mut state, 1);
            assert!(Instant::now() < end, "{name}: {:?}", log.lock().unwrap());
        }
        assert_eq!(
            probe_body_attr(&state.pipeline, name).unwrap(),
            format!("401 {server}{path}")
        );
    }
    for path in ["direct", "redirect", "final"] {
        assert_eq!(requests(&log, path), 1);
    }
    let records = log.lock().unwrap();
    assert_eq!(records.len(), 3);
    for record in records.iter() {
        for sensitive in ["authorization:", "hidden", "secret", "fragment"] {
            assert!(!record.contains(sensitive), "{record}");
        }
    }
}
