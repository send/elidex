//! `terminate()` and a navigation end a dedicated worker also while its tasks keep queueing
//! tasks (HTML §10.2.4 terminate a worker, steps 1 and 2).

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use elidex_net::broker::{spawn_network_process, NetworkProcessHandle};

use super::event_loop::pump_turn;
use super::navigation::{handle_navigate, HistoryCursorOp};
use super::test_support::{build_test_content_state_with_network, eval, url};
use super::ContentState;
use crate::net_test_support::client;

type Log = Arc<Mutex<Vec<String>>>;

/// Defines `note`, which appends to the `log` in the storage.
const NOTE: &str = "globalThis.note = (x) => localStorage.setItem('log',
    (localStorage.getItem('log') || '') + x + ';');";

/// The document opens `d` at version 2.
const OPEN_2: &str = "const r = indexedDB.open('d', 2);
    r.onupgradeneeded = (e) => note('upgradeneeded ' + e.oldVersion);
    r.onblocked = () => note('blocked');
    r.onsuccess = () => note('success');
    r.onerror = () => note('error');";

fn stored(state: &ContentState, at: &url::Url) -> String {
    let origin = at.origin().ascii_serialization();
    let log = state.web_storage.local_get(&origin, "log");
    log.unwrap_or_default()
}

fn turns(state: &mut ContentState, count: usize) {
    for _ in 0..count {
        assert!(pump_turn(state, &mut Instant::now()).is_continue());
    }
}

/// A server on a local port that logs each request line and answers with an empty page.
fn serve(log: &Log) -> url::Url {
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
            while lines
                .next()
                .is_some_and(|line| line.is_ok_and(|line| !line.is_empty()))
            {}
            log.lock().unwrap().push(request);
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-length: 0\r\n\
                 access-control-allow-origin: *\r\nconnection: close\r\n\r\n"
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
    t.oncomplete = () => { ping('complete'); setInterval(() => ping('ping'), 50); };";

/// The worker's transaction always has a request that waits, and each pings. It gives up
/// after 40 s, so that no thread spins for ever.
const BUSY_WORKER: &str = "const s = t.objectStore('s');
    t.oncomplete = () => ping('complete');
    const end = Date.now() + 40000;
    let last = 0;
    const again = () => {
        if (Date.now() - last > 50) { last = Date.now(); ping('ping'); }
        if (Date.now() < end) s.get(1).onsuccess = again;
    };
    s.put('two', 1).onsuccess = again;";

#[derive(Debug, PartialEq)]
struct WorkerEnd {
    committed_before: bool,
    ended: bool,
    later_open: String,
}

/// Starts a worker that opens `d` at version 1 and then runs `body` with a readwrite
/// transaction `t`, ends it by `end`, and opens `d` at version 2 in the page.
fn end_worker(body: &str, navigation: bool) -> WorkerEnd {
    let log = Log::default();
    let server = serve(&log);
    let process: NetworkProcessHandle = spawn_network_process(client(true));
    let (mut state, _browser) = build_test_content_state_with_network(
        "<body></body>",
        server.clone(),
        Rc::new(process.create_renderer_handle()),
    );
    state.nav_controller.push(server.clone());
    let body = body.replace('\n', " ");
    eval(
        &mut state.pipeline,
        &format!(
            "{NOTE}
             globalThis.worker = new Worker(`data:text/javascript,
                 const ping = (p) => {{ fetch('{server}' + p).catch(() => {{}}); }};
                 const r = indexedDB.open('d', 1);
                 r.onupgradeneeded = () => r.result.createObjectStore('s');
                 r.onsuccess = () => {{
                     const t = r.result.transaction('s', 'readwrite');
                     {body}
                 }};`);
             worker.onerror = (e) => note('worker error ' + e.message);"
        ),
    );
    // The worker runs and its connection is open.
    let deadline = Instant::now() + Duration::from_secs(20);
    while requests(&log, "ping") < 3 {
        turns(&mut state, 1);
        assert!(
            Instant::now() < deadline,
            "control: the worker pings: {:?} {}",
            log.lock().unwrap(),
            stored(&state, &server)
        );
    }
    let committed_before = requests(&log, "complete") > 0;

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
    let ended = loop {
        turns(&mut state, 1);
        let count = requests(&log, "ping");
        std::thread::sleep(Duration::from_millis(500));
        if requests(&log, "ping") == count {
            break true;
        }
        if Instant::now() >= deadline {
            break false;
        }
    };

    eval(&mut state.pipeline, &format!("{NOTE}{OPEN_2}"));
    turns(&mut state, 5);
    let observed = WorkerEnd {
        committed_before,
        ended,
        later_open: stored(&state, &server),
    };
    observed
}

fn expected(committed_before: bool) -> WorkerEnd {
    WorkerEnd {
        committed_before,
        ended: true,
        later_open: "upgradeneeded 0;success;".to_owned(),
    }
}

/// Controls: a worker whose task queue runs empty between turns ends.
#[test]
fn control_terminate_ends_an_idle_worker() {
    assert_eq!(end_worker(IDLE_WORKER, false), expected(true));
}

#[test]
fn control_navigation_ends_an_idle_worker() {
    assert_eq!(end_worker(IDLE_WORKER, true), expected(true));
}

#[test]
fn terminate_ends_a_worker_with_an_open_transaction() {
    assert_eq!(end_worker(BUSY_WORKER, false), expected(false));
}

#[test]
fn navigation_ends_a_worker_with_an_open_transaction() {
    assert_eq!(end_worker(BUSY_WORKER, true), expected(false));
}
