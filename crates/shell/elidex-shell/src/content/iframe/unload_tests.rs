//! When the document of a frame gets `beforeunload` and `unload`: at the parent's
//! navigation and close, and at its own navigation; not when its element is removed. The
//! cells are B1 to B9 of `docs/plans/2026-12-unload-at-commit.md` §10.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use elidex_ecs::Entity;
use elidex_net::broker::{spawn_network_process, NetworkHandle, NetworkProcessHandle};
use elidex_plugin::{SandboxingFlagSet, SecurityOrigin};
use elidex_script_session::{HostDriver, NavigableId, WindowRoutes};

use super::*;
use crate::content::test_support::{
    base, build_test_content_state_with_network, build_test_content_state_with_url, capture_routes,
    entity, eval, in_process_entry, send, serve_page, synth_loaded, url,
};
use crate::content::ContentState;
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};
use crate::net_test_support::{client, sent_requests};

type Browser = LocalChannel<BrowserToContent, ContentToBrowser>;
type FrameEnd = LocalChannel<IframeToBrowser, BrowserToIframe>;
type Log = Arc<Mutex<Vec<String>>>;

const NEXT: &str = "https://example.com/next";

/// A script that appends `name` and the type of both events to the storage's `log`.
fn logging(name: &str) -> String {
    format!(
        "<script>for (const type of ['beforeunload', 'unload'])
             window.addEventListener(type, () => localStorage.setItem('log',
                 (localStorage.getItem('log') || '') + '{name}:' + type + ';'));</script>"
    )
}

/// An `<iframe id>` whose document logs under its id and then has `html`.
fn logging_frame(id: &str, html: &str) -> String {
    let srcdoc = format!("{}{html}", logging(id)).replace('"', "&quot;");
    format!("<iframe id=\"{id}\" srcdoc=\"{srcdoc}\"></iframe>")
}

fn silent() -> Rc<NetworkHandle> {
    Rc::new(NetworkHandle::mock_with_responses(Vec::new()))
}

/// A page at [`base`] that logs as `top` and then has `html`.
fn page(html: &str) -> (ContentState, Browser, Rc<NetworkHandle>) {
    let network = silent();
    let (mut state, browser) = build_test_content_state_with_network(
        &format!("{}{html}", logging("top")),
        base(),
        Rc::clone(&network),
    );
    state.nav_controller.push(base());
    (state, browser, network)
}

fn stored_log(state: &ContentState) -> String {
    let origin = base().origin().ascii_serialization();
    let log = state.web_storage.local_get(&origin, "log");
    log.unwrap_or_default()
}

/// Puts an entry for the element `id` in the registry whose thread is `run`.
fn stub_frame(
    state: &mut ContentState,
    id: &str,
    run: impl FnOnce(FrameEnd) + Send + 'static,
) -> Entity {
    let element = entity(state, id);
    let (parent, child) = crate::ipc::channel_pair();
    let entry = IframeEntry {
        handle: IframeHandle::OutOfProcess(OutOfProcessIframe {
            generation: crate::DocumentActivation::new(true).generation,
            needs_animation_frame: false,
            channel: parent,
            display_list: elidex_render::DisplayList::default(),
            thread: Some(std::thread::spawn(move || run(child))),
        }),
        navigable: state.pipeline.dom.iframe_navigable(element),
        loaded_src: None,
        loaded_srcdoc: None,
    };
    drop(state.iframes.remove(element));
    state
        .iframes
        .insert(element, entry, true, &mut state.pipeline);
    element
}

/// Logs the messages that ask or end, answers, and ends as a frame thread does.
fn log_and_answer(end: &FrameEnd, log: &Log) {
    while let Ok(message) = end.recv_timeout(Duration::from_secs(20)) {
        let line = match message {
            BrowserToIframe::BeforeUnload(answer) => {
                log.lock().unwrap().push("BeforeUnload".to_owned());
                answer.send(()).unwrap();
                continue;
            }
            BrowserToIframe::Unload => "Unload",
            BrowserToIframe::Shutdown => "Shutdown",
            _ => continue,
        };
        log.lock().unwrap().push(line.to_owned());
        return;
    }
}

/// B1. The document of a removed frame is destroyed, not unloaded (HTML §4.8.5).
#[test]
fn a_removed_frame_gets_no_event() {
    let (mut state, _browser, network) = page(&logging_frame(
        "f",
        "<script>new WebSocket('wss://example.com/socket');</script>",
    ));
    let element = entity(&state, "f");
    let _ = network.drain_recorded_outgoing();

    eval(&mut state.pipeline, "document.getElementById('f').remove()");
    assert!(rescan_iframes_by_diff(&mut state));

    assert!(state.iframes.get(element).is_none());
    assert_eq!(stored_log(&state), "");
    let outgoing = network.drain_recorded_outgoing();
    assert!(
        outgoing.iter().any(|m| m.starts_with("WebSocketClose")),
        "{outgoing:?}"
    );
}

/// A removed frame runs no script again, neither for an answer or a worker's message that
/// waits nor for a later one, and its worker ends.
#[test]
fn a_removed_frame_runs_no_script_and_its_worker_ends() {
    let log = Log::default();
    let server = serve(&log);
    let child = format!(
        "<script>
            const ran = () => localStorage.setItem('ran', 'yes');
            fetch('/answer').then(ran, ran);
            globalThis.worker = new Worker(`data:text/javascript,setInterval(() => {{
                postMessage(1);
                fetch('{server}ping').catch(() => {{}});
            }}, 10)`);
            worker.onmessage = ran;
        </script>"
    );
    let html = format!("<iframe id=\"f\" srcdoc=\"{child}\"></iframe>");
    let (mut state, _browser, _process) = page_on_the_network(&html, &server);
    // The worker runs, and the frame's answer has arrived or is on its way.
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let lines = log.lock().unwrap().clone();
        if ["GET /answer", "GET /ping"]
            .iter()
            .all(|line| lines.iter().any(|l| l == line))
        {
            break;
        }
        assert!(Instant::now() < deadline, "{lines:?}");
        std::thread::sleep(Duration::from_millis(5));
    }

    eval(&mut state.pipeline, "document.getElementById('f').remove()");
    assert!(rescan_iframes_by_diff(&mut state));

    let mut last_frame = Instant::now();
    for _ in 0..3 {
        let turn = crate::content::event_loop::pump_turn(&mut state, &mut last_frame);
        assert!(turn.is_continue());
    }
    // The worker sends a request every 10 ms, and none came for 300 ms.
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let count = log.lock().unwrap().len();
        std::thread::sleep(Duration::from_millis(300));
        if log.lock().unwrap().len() == count {
            break;
        }
        assert!(Instant::now() < deadline, "the worker still runs");
    }
    let origin = server.origin().ascii_serialization();
    assert_eq!(state.web_storage.local_get(&origin, "ran"), None);
}

/// B2. A frame's document is asked before the load of the next one, and unloaded after
/// that load and before the scripts of the next one.
#[test]
fn a_frame_navigation_unloads_after_the_load() {
    for answered in [true, false] {
        let child = "<script>
            window.addEventListener('beforeunload', () => { fetch('/b'); });
            window.addEventListener('unload', () => { fetch('/u'); });
        </script>";
        let (mut state, _browser) = build_test_content_state_with_url(
            &format!("<iframe id=\"f\" srcdoc=\"{child}\"></iframe>"),
            base(),
        );
        if answered {
            serve_page(&mut state, &url(NEXT), "<script>fetch('/n')</script>");
        } else {
            state.pipeline.network_handle = silent();
        }
        let network = Rc::clone(&state.pipeline.network_handle);
        // The frame's document sends through the network of the page.
        let element = entity(&state, "f");
        let entry = state.iframes.get_mut(element).unwrap();
        let IframeHandle::InProcess(frame) = &mut entry.handle else {
            panic!("expected an in-process frame");
        };
        frame
            .pipeline
            .runtime
            .install_network_handle(Rc::clone(&network));

        eval(
            &mut state.pipeline,
            "const f = document.getElementById('f');
             f.removeAttribute('srcdoc'); f.src = '/next';",
        );
        assert!(rescan_iframes_by_diff(&mut state));

        let mut expected = vec![
            "GET https://example.com/b".to_owned(),
            format!("GET {NEXT}"),
            "GET https://example.com/u".to_owned(),
        ];
        if answered {
            expected.push("GET https://example.com/n".to_owned());
        }
        assert_eq!(sent_requests(&network), expected, "answered: {answered}");
        assert_eq!(
            in_process_entry(&state).pipeline.is_error_document(),
            !answered
        );
    }
}

/// A server on a local port that logs each request line and answers with a page. Its page
/// at `/next` requests `/n`.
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
            // Up to the empty line that ends the header.
            while lines
                .next()
                .is_some_and(|line| line.is_ok_and(|line| !line.is_empty()))
            {}
            let path = request.split(' ').nth(1).unwrap_or_default().to_owned();
            log.lock().unwrap().push(format!("GET {path}"));
            let body = "<script>fetch('/n')</script>";
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-length: {}\r\n\
                 connection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    url(&address)
}

/// A page with `html` at `at`, over a network process that may reach local addresses.
fn page_on_the_network(html: &str, at: &url::Url) -> (ContentState, Browser, NetworkProcessHandle) {
    let process = spawn_network_process(client(true));
    let (mut state, browser) = build_test_content_state_with_network(
        html,
        at.clone(),
        Rc::new(process.create_renderer_handle()),
    );
    state.nav_controller.push(at.clone());
    (state, browser, process)
}

/// The log, once it has `count` lines.
fn wait_for(log: &Log, count: usize) -> Vec<String> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let lines = log.lock().unwrap().clone();
        if lines.len() >= count {
            return lines;
        }
        assert!(Instant::now() < deadline, "{lines:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// B2t. The same for a document in a thread.
#[test]
fn a_frame_thread_is_asked_before_the_load_and_unloaded_after_it() {
    let log = Log::default();
    let server = serve(&log);
    let (mut state, _browser, _process) = page_on_the_network("<iframe id='f'></iframe>", &server);
    let stub_log = Arc::clone(&log);
    stub_frame(&mut state, "f", move |end| log_and_answer(&end, &stub_log));

    eval(
        &mut state.pipeline,
        "document.getElementById('f').src = '/next'",
    );
    assert!(rescan_iframes_by_diff(&mut state));

    assert_eq!(
        wait_for(&log, 4),
        ["BeforeUnload", "GET /next", "Unload", "GET /n"]
    );
}

/// B3. A fresh navigation asks every document, a reload the top one only; both unload in
/// tree order, the top document last.
#[test]
fn the_frames_are_asked_and_unloaded_in_tree_order() {
    let frames: String = (1..8)
        .map(|n| logging_frame(&format!("f{n}"), ""))
        .collect();
    for (message, asks_frames) in [
        (BrowserToContent::Navigate(url(NEXT)), true),
        (BrowserToContent::Reload, false),
    ] {
        let (mut state, _browser, _network) = page(&frames);
        eval(
            &mut state.pipeline,
            &format!(
                "const late = document.createElement('iframe');
                 late.id = 'f0';
                 late.srcdoc = `{}`;
                 const f1 = document.getElementById('f1');
                 f1.parentNode.insertBefore(late, f1);",
                logging("f0")
            ),
        );
        rescan_iframes_by_diff(&mut state);
        assert_eq!(state.iframes.len(), 8);
        let canceling = entity(&state, "f3");
        let IframeHandle::InProcess(frame) = &mut state.iframes.get_mut(canceling).unwrap().handle
        else {
            panic!("expected an in-process frame");
        };
        eval(
            &mut frame.pipeline,
            "window.addEventListener('beforeunload', e => e.preventDefault())",
        );

        send(&mut state, message);

        let of_frames = |event: &str| -> String {
            let lines = [0, 1, 2, 3, 4, 5, 6, 7].map(|n| format!("f{n}:{event};"));
            lines.concat()
        };
        let asked = if asks_frames {
            of_frames("beforeunload")
        } else {
            String::new()
        };
        assert_eq!(
            stored_log(&state),
            format!("top:beforeunload;{asked}{}top:unload;", of_frames("unload"))
        );
        assert!(state.pipeline.is_error_document());
        assert!(state.iframes.is_empty());
    }
}

/// B4. A frame that the document's own `beforeunload` listener removes gets no event, and
/// is destroyed.
#[test]
fn a_frame_removed_by_the_parents_beforeunload_gets_no_event() {
    let removing = "<script>window.addEventListener('beforeunload',
        () => document.getElementById('f').remove());</script>";
    let html = format!("{}{removing}", logging_frame("f", ""));

    let (mut state, _browser, _network) = page(&html);
    send(&mut state, BrowserToContent::Navigate(url(NEXT)));
    assert_eq!(stored_log(&state), "top:beforeunload;top:unload;");

    let (mut state, _browser, _network) = page(&html);
    let log = Log::default();
    let stub_log = Arc::clone(&log);
    stub_frame(&mut state, "f", move |end| log_and_answer(&end, &stub_log));
    send(&mut state, BrowserToContent::Navigate(url(NEXT)));
    assert_eq!(*log.lock().unwrap(), ["Shutdown"]);
}

/// A real frame thread whose document has `script` and posts the type of both events. It
/// is not started: [`IframeRegistry::activate`], or `Activate`, starts it.
fn posting_thread(script: &str) -> IframeEntry {
    posting_thread_with_storage(script, crate::content::test_support::test_web_storage())
}

fn posting_thread_with_storage(
    script: &str,
    storage: Arc<elidex_storage_core::WebStorageManager>,
) -> IframeEntry {
    let html = format!(
        "<script>for (const type of ['beforeunload', 'unload'])
             window.addEventListener(type, () => parent.postMessage(type, '*'));
         {script}</script>"
    );
    let at = "https://child.example/";
    make_out_of_process_entry(
        synth_loaded(&html, at),
        crate::PreEvalFrameState {
            origin: SecurityOrigin::from_url(&url(at)),
            sandbox_flags: SandboxingFlagSet::unsandboxed(),
            iframe_depth: 1,
            credentialless: false,
            referrer: None,
            about_base_url: None,
            top_level_creation_url: Some(base()),
            srcdoc_referrer_source: None,
        },
        crate::ipc::DeviceFacts::default(),
        Arc::default(),
        crate::DocumentActivation::new(true),
        SecurityOrigin::from_url(&base()),
        Some(storage),
    )
}

#[test]
fn frame_thread_writes_to_the_supplied_profile() {
    let storage = crate::content::test_support::test_web_storage();
    let entry = posting_thread_with_storage(
        "localStorage.setItem('frame', 'loaded');",
        Arc::clone(&storage),
    );
    let IframeHandle::OutOfProcess(mut frame) = entry.handle else {
        panic!("expected a frame in a thread");
    };
    let (routes, _posted) = capture_routes();
    frame
        .channel
        .send(BrowserToIframe::Activate {
            visible: true,
            routes,
        })
        .unwrap();
    frame.channel.send(BrowserToIframe::Shutdown).unwrap();
    frame.thread.take().unwrap().join().unwrap();
    assert_eq!(
        storage
            .local_get("https://child.example", "frame")
            .as_deref(),
        Some("loaded")
    );
}

/// B5. What a frame thread does for each of the three messages.
#[test]
fn a_frame_thread_answers_unloads_or_only_ends() {
    for (last, posts) in [
        (BrowserToIframe::Unload, &["unload"][..]),
        (BrowserToIframe::Shutdown, &[]),
    ] {
        let IframeHandle::OutOfProcess(mut frame) = posting_thread("").handle else {
            panic!("expected a frame in a thread");
        };
        let (routes, posted) = capture_routes();
        let visible = true;
        frame
            .channel
            .send(BrowserToIframe::Activate { visible, routes })
            .unwrap();
        // The thread lives after its answer.
        for _ in 0..2 {
            let (answer, answered) = crossbeam_channel::bounded(1);
            frame
                .channel
                .send(BrowserToIframe::BeforeUnload(answer))
                .unwrap();
            answered.recv_timeout(Duration::from_secs(20)).unwrap();
            assert_eq!(posted.try_recv().unwrap().data, "beforeunload");
            assert!(posted.try_recv().is_err());
        }

        frame.channel.send(last).unwrap();
        frame.thread.take().unwrap().join().unwrap();

        let got: Vec<_> = posted.try_iter().map(|message| message.data).collect();
        assert_eq!(got, posts);
    }
}

/// B6. The navigation waits for the answer of a frame thread before its request, and the
/// document for the end of the thread before its own `unload`.
#[test]
fn the_document_waits_for_its_frame_threads() {
    for close in [false, true] {
        let (mut state, browser, _network) = page("<iframe id='f'></iframe>");
        state.pipeline.runtime.seed_sw_client(Some(base()), &[]);
        let storage = Arc::clone(&state.web_storage);
        let log = Log::default();
        let stub_log = Arc::clone(&log);
        stub_frame(&mut state, "f", move |end| {
            let note = |line: String| stub_log.lock().unwrap().push(line);
            let mut browser = Some(browser);
            while let Ok(message) = end.recv_timeout(Duration::from_secs(20)) {
                match message {
                    BrowserToIframe::BeforeUnload(answer) => {
                        std::thread::sleep(Duration::from_millis(50));
                        // Dropping its end lets the wait for the service worker end.
                        let sent = browser.take().unwrap();
                        let asked = std::iter::from_fn(|| sent.try_recv().ok())
                            .any(|m| matches!(m, ContentToBrowser::SwFetchRequest { .. }));
                        note(format!("requested before the answer: {asked}"));
                        answer.send(()).unwrap();
                    }
                    BrowserToIframe::Unload => {
                        std::thread::sleep(Duration::from_millis(50));
                        let origin = base().origin().ascii_serialization();
                        let top = storage.local_get(&origin, "log").unwrap_or_default();
                        note(top);
                        return;
                    }
                    _ => {}
                }
            }
        });

        let message = if close {
            BrowserToContent::Shutdown
        } else {
            BrowserToContent::Navigate(url(NEXT))
        };
        assert_eq!(
            crate::content::message_dispatch::handle_message(message, &mut state),
            !close
        );

        assert_eq!(
            *log.lock().unwrap(),
            ["requested before the answer: false", "top:beforeunload;"],
            "close: {close}"
        );
        assert_eq!(stored_log(&state), "top:beforeunload;top:unload;");
    }
}

/// B7. A thread that ends without an answer does not hold the navigation.
#[test]
fn a_frame_thread_that_ends_without_an_answer_holds_nothing() {
    let (mut state, _browser, _network) = page("<iframe id='f'></iframe>");
    stub_frame(&mut state, "f", |end| {
        while !matches!(
            end.recv_timeout(Duration::from_secs(20)),
            Ok(BrowserToIframe::BeforeUnload(_)) | Err(_)
        ) {}
    });

    send(&mut state, BrowserToContent::Navigate(url(NEXT)));

    assert!(state.pipeline.is_error_document());
    assert_eq!(stored_log(&state), "top:beforeunload;top:unload;");
}

/// B8. The navigation of a frame thread's own document, answered with a document, without
/// one, and not at all.
#[test]
fn a_navigation_in_a_frame_thread_fires_both_events() {
    use crate::net_test_support::status_handle;
    let both = &["beforeunload", "unload"][..];
    for (network, posts) in [
        (status_handle(200, &url(NEXT), &[], "<p>next</p>"), both),
        (status_handle(204, &url(NEXT), &[], ""), &both[..1]),
        (silent(), both),
    ] {
        let (mut state, _browser) = build_test_content_state_with_url("<p>old</p>", base());
        let frame = &mut state.pipeline;
        let (routes, posted) = capture_routes();
        frame.runtime.install_window_routes(routes.clone());
        eval(
            frame,
            "for (const type of ['beforeunload', 'unload'])
                 window.addEventListener(type, () => parent.postMessage(type, '*'));",
        );
        let (_parent, child) = crate::ipc::channel_pair();

        thread::handle_navigate(
            frame,
            &url(NEXT),
            crate::DocumentActivation::new(true),
            &child,
            &routes,
            &SecurityOrigin::from_url(&base()),
            |url, viewport, grant, inputs| {
                crate::document_activation::build_url_with_handle(
                    url,
                    viewport,
                    grant,
                    inputs,
                    Rc::clone(&network),
                    Arc::default(),
                    Some(Arc::clone(&state.web_storage)),
                )
            },
        );

        let got: Vec<_> = posted.try_iter().map(|message| message.data).collect();
        assert_eq!(got, posts);
    }
}

/// B9. A thread that still runs its initial scripts is asked when they are done, and the
/// navigation waits for it.
#[test]
fn a_busy_frame_thread_is_asked_after_its_initial_scripts() {
    let log = Log::default();
    let server = serve(&log);
    let (mut state, _browser, _process) = page_on_the_network("<iframe id='f'></iframe>", &server);
    let element = entity(&state, "f");
    let mut entry = posting_thread(
        "const end = Date.now() + 200; while (Date.now() < end) {}
         parent.postMessage('ready', '*');",
    );
    entry.navigable = state.pipeline.dom.iframe_navigable(element);
    let parent = NavigableId::fresh();
    let posts = Arc::clone(&log);
    let routes = WindowRoutes {
        parent: parent.clone(),
        top: parent,
        send: Arc::new(move |message| posts.lock().unwrap().push(message.data)),
    };
    drop(state.iframes.remove(element));
    state.iframes.activate(element, entry, true, routes);

    let next = server.join("next").unwrap();
    send(&mut state, BrowserToContent::Navigate(next.clone()));

    assert_eq!(state.pipeline.url, Some(next));
    assert_eq!(
        wait_for(&log, 5),
        ["ready", "beforeunload", "GET /next", "unload", "GET /n"]
    );
}
