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
use elidex_plugin::{CssColor, SandboxingFlagSet, SecurityOrigin};
use elidex_script_session::{HostDriver, NavigableId, WindowRoutes};

use super::*;
use crate::content::picture_tests::paints;
use crate::content::test_support::{
    base, build_test_content_state_with_network, build_test_content_state_with_url, capture_routes,
    entity, eval, in_process_entry, send, serve_page, synth_loaded, url,
};
use crate::content::unload_prompt_tests::answering;
use crate::content::ContentState;
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel, UnloadAnswer};
use crate::net_test_support::{client, sent_requests};

pub(super) type Browser = LocalChannel<BrowserToContent, ContentToBrowser>;
pub(super) type FrameEnd = LocalChannel<IframeToBrowser, BrowserToIframe>;
pub(super) type Log = Arc<Mutex<Vec<String>>>;

pub(super) const NEXT: &str = "https://example.com/next";

/// A script that appends `name` and the type of both events to the storage's `log`.
fn logging(name: &str) -> String {
    format!(
        "<script>for (const type of ['beforeunload', 'unload'])
             window.addEventListener(type, () => localStorage.setItem('log',
                 (localStorage.getItem('log') || '') + '{name}:' + type + ';'));</script>"
    )
}

/// An `<iframe id>` whose document logs under its id and then has `html`.
pub(super) fn logging_frame(id: &str, html: &str) -> String {
    let srcdoc = format!("{}{html}", logging(id)).replace('"', "&quot;");
    format!("<iframe id=\"{id}\" srcdoc=\"{srcdoc}\"></iframe>")
}

fn silent() -> Rc<NetworkHandle> {
    Rc::new(NetworkHandle::mock_with_responses(Vec::new()))
}

/// A page at [`base`] that logs as `top` and then has `html`.
pub(super) fn page(html: &str) -> (ContentState, Browser, Rc<NetworkHandle>) {
    let network = silent();
    let (mut state, browser) = build_test_content_state_with_network(
        &format!("{}{html}", logging("top")),
        base(),
        Rc::clone(&network),
    );
    state.nav_controller.push(base());
    (state, browser, network)
}

pub(super) fn stored_log(state: &ContentState) -> String {
    let origin = base().origin().ascii_serialization();
    let log = state.web_storage.local_get(&origin, "log");
    log.unwrap_or_default()
}

/// Puts an entry for the element `id` in the registry whose thread is `run`.
pub(super) fn stub_frame(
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
pub(super) fn log_and_answer(end: &FrameEnd, log: &Log) {
    while let Ok(message) = end.recv_timeout(Duration::from_secs(20)) {
        let line = match message {
            BrowserToIframe::BeforeUnload(answer) => {
                log.lock().unwrap().push("BeforeUnload".to_owned());
                answer.send(FrameAnswer::Continue).unwrap();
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
            let (mime, body) = match path.as_str() {
                "/styled" => ("text/html", "<link rel=stylesheet href='/child.css'>"),
                "/child.css" => ("text/css", "body { color: red }"),
                _ => ("text/html", "<script>fetch('/n')</script>"),
            };
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\ncontent-type: {mime}\r\ncontent-length: {}\r\n\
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
pub(super) fn wait_for(log: &Log, count: usize) -> Vec<String> {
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
    )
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
            let got = answered.recv_timeout(Duration::from_secs(20)).unwrap();
            assert!(matches!(got, FrameAnswer::Continue));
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
                        answer.send(FrameAnswer::Continue).unwrap();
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
            |url, viewport, grant, inputs, storage| {
                crate::document_activation::prepare_url_with_handle(
                    url,
                    viewport,
                    grant,
                    inputs,
                    Rc::clone(&network),
                    Arc::default(),
                    storage,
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

/// A listener that asks for the prompt.
pub(super) const ASKS: &str = "window.addEventListener('beforeunload', e => e.preventDefault());";

/// Sends `BeforeUnload` and returns where the answer comes.
fn ask(
    channel: &LocalChannel<BrowserToIframe, IframeToBrowser>,
) -> crossbeam_channel::Receiver<FrameAnswer> {
    let (answer, answered) = crossbeam_channel::bounded(1);
    channel.send(BrowserToIframe::BeforeUnload(answer)).unwrap();
    answered
}

/// The end that comes with the answer of a document that wants a prompt.
#[track_caller]
fn held_by(
    answered: &crossbeam_channel::Receiver<FrameAnswer>,
) -> crossbeam_channel::Sender<std::convert::Infallible> {
    match answered.recv_timeout(Duration::from_secs(20)).unwrap() {
        FrameAnswer::WantsPrompt(end) => end,
        FrameAnswer::Continue => panic!("the document wants a prompt"),
    }
}

/// A real frame thread whose document was touched and asks for the prompt.
fn asking_thread() -> OutOfProcessIframe {
    let IframeHandle::OutOfProcess(frame) = posting_thread(ASKS).handle else {
        panic!("expected a frame in a thread");
    };
    let (routes, _posted) = capture_routes();
    for message in [
        BrowserToIframe::Activate {
            visible: true,
            routes,
        },
        BrowserToIframe::KeyEvent {
            event_type: "keydown".to_owned(),
            key: "a".to_owned(),
            code: String::new(),
            repeat: false,
            mods: crate::ipc::ModifierState::default(),
        },
    ] {
        frame.channel.send(message).unwrap();
    }
    frame
}

#[track_caller]
fn assert_ends(thread: std::thread::JoinHandle<()>) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !thread.is_finished() {
        assert!(Instant::now() < deadline, "the thread is still held");
        std::thread::sleep(Duration::from_millis(5));
    }
    thread.join().unwrap();
}

/// C12b of `docs/plans/2026-12-beforeunload-prompt.md`: a frame thread whose document wants
/// a prompt handles no message until the end that came with its answer is dropped.
#[test]
fn a_frame_thread_that_wants_a_prompt_stands_still() {
    let OutOfProcessIframe {
        channel, thread, ..
    } = asking_thread();

    let end = held_by(&ask(&channel));
    let second = ask(&channel);
    assert_eq!(
        second.recv_timeout(Duration::from_millis(200)).err(),
        Some(crossbeam_channel::RecvTimeoutError::Timeout)
    );
    drop(end);
    let end = held_by(&second);

    // The parent is gone, and the thread ends once nothing holds it.
    drop(channel);
    let thread = thread.unwrap();
    std::thread::sleep(Duration::from_millis(50));
    assert!(!thread.is_finished());
    drop(end);
    assert_ends(thread);
}

/// A started frame thread whose document adds a red box and starts an animation when it gets a
/// message.
fn changing_thread() -> OutOfProcessIframe {
    let script = "addEventListener('message', () => {
        const style = document.createElement('style');
        style.textContent = '@keyframes k { to { opacity: 0 } } p { animation: k 20s infinite }';
        const box = document.createElement('div');
        box.setAttribute('style', 'height: 20px; background: red');
        document.body.append(style, box, document.createElement('p'));
    });";
    let IframeHandle::OutOfProcess(frame) = posting_thread(script).handle else {
        panic!("expected a frame in a thread");
    };
    let (routes, _posted) = capture_routes();
    let visible = true;
    let activate = BrowserToIframe::Activate { visible, routes };
    frame.channel.send(activate).unwrap();
    frame
}

/// C12h: while the parent waits for the user, a frame thread that goes on sends no list, but
/// its other messages. What changed meanwhile comes after the wait, although nothing else
/// happens in the frame.
#[test]
fn a_frame_thread_sends_no_list_while_the_parent_waits() {
    let frame = changing_thread();
    // Whether the next list has the box.
    let next_list = || loop {
        let message = frame.channel.recv_timeout(Duration::from_secs(20)).unwrap();
        if let IframeToBrowser::Picture(update) = message {
            break paints(update.page.as_ref().unwrap(), CssColor::RED);
        }
    };
    assert!(!next_list());

    let (end, open) = crossbeam_channel::bounded(0);
    frame
        .channel
        .send(BrowserToIframe::ParentWaits(open))
        .unwrap();
    // The answer to a later message: the thread knows of the wait.
    let answer = ask(&frame.channel).recv_timeout(Duration::from_secs(20));
    assert!(matches!(answer, Ok(FrameAnswer::Continue)));
    while frame.channel.try_recv().is_ok() {}
    let change = BrowserToIframe::TestWindowMessage {
        data: "1".to_owned(),
        origin: "https://example.com".to_owned(),
    };
    frame.channel.send(change).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let unread: Vec<_> = std::iter::from_fn(|| frame.channel.try_recv().ok()).collect();
    let is_list = |message: &IframeToBrowser| matches!(message, IframeToBrowser::Picture(_));
    assert!(!unread.iter().any(is_list));
    let is_wish = |m: &IframeToBrowser| matches!(m, IframeToBrowser::WantsAnimationFrame(true));
    assert!(unread.iter().any(is_wish));

    drop(end);
    assert!(next_list(), "the change comes after the wait");
    frame.channel.send(BrowserToIframe::Shutdown).unwrap();
    assert_ends(frame.thread.unwrap());
}

/// C12i: without a prompt a frame thread sends a list at each frame, read or not. The parent
/// that reads now and then gets the newest one.
#[test]
fn a_frame_thread_sends_its_list_at_each_frame() {
    let frame = changing_thread();
    let deadline = Instant::now() + Duration::from_secs(20);
    // More than its other messages can be: nothing is animated here.
    while frame.channel.len() < 10 {
        assert!(Instant::now() < deadline, "{}", frame.channel.len());
        std::thread::sleep(Duration::from_millis(5));
    }
    frame.channel.send(BrowserToIframe::Shutdown).unwrap();
    assert_ends(frame.thread.unwrap());
}

/// C12g: the parent ends, as by a panic, after the frame has answered and before it reads the
/// answer.
#[test]
fn an_answer_that_nobody_reads_holds_no_frame_thread() {
    let OutOfProcessIframe {
        channel, thread, ..
    } = asking_thread();
    let answered = ask(&channel);
    let deadline = Instant::now() + Duration::from_secs(20);
    while answered.is_empty() {
        assert!(Instant::now() < deadline, "the frame does not answer");
        std::thread::sleep(Duration::from_millis(5));
    }

    drop(answered);
    drop(channel);

    assert_ends(thread.unwrap());
}

/// Asks for a prompt, logs when it goes on, and then does what [`log_and_answer`] does.
pub(super) fn want_prompt_and_log(end: &FrameEnd, log: &Log) {
    let answer = loop {
        match end.recv_timeout(Duration::from_secs(20)) {
            Ok(BrowserToIframe::BeforeUnload(answer)) => break answer,
            Ok(_) => {}
            Err(_) => return,
        }
    };
    log.lock().unwrap().push("BeforeUnload".to_owned());
    let (held, release) = crossbeam_channel::bounded(0);
    answer.send(FrameAnswer::WantsPrompt(held)).unwrap();
    let line = match release.recv_timeout(Duration::from_secs(20)) {
        Err(crossbeam_channel::RecvTimeoutError::Disconnected) => "released",
        _ => "held to the limit",
    };
    log.lock().unwrap().push(line.to_owned());
    log_and_answer(end, log);
}

/// The answers of a frame in this thread and of a frame thread, which is held as long as
/// the answers live.
#[test]
fn the_answers_of_the_frames_hold_their_threads() {
    for (in_process, in_a_thread) in [(false, false), (true, false), (false, true), (true, true)] {
        let html = format!("{}<iframe id='t'></iframe>", logging_frame("f", ""));
        let (mut state, _browser, _network) = page(&html);
        let log = Log::default();
        let stub_log = Arc::clone(&log);
        stub_frame(&mut state, "t", move |end| {
            if in_a_thread {
                want_prompt_and_log(&end, &stub_log);
            } else {
                log_and_answer(&end, &stub_log);
            }
        });
        let element = entity(&state, "f");
        let IframeHandle::InProcess(frame) = &mut state.iframes.get_mut(element).unwrap().handle
        else {
            panic!("expected an in-process frame");
        };
        eval(
            &mut frame.pipeline,
            "const i = document.createElement('input'); document.body.append(i);
             window.addEventListener('beforeunload', () => { i.value = 'changed'; });",
        );
        frame.pipeline.update_due = false;
        if in_process {
            eval(&mut frame.pipeline, ASKS);
            frame.pipeline.notify_user_activation();
        }

        let asked = ask_documents_to_unload(&mut state.iframes, &state.pipeline);

        assert_eq!(asked.wants_prompt, in_process || in_a_thread);
        // The listener changed the frame, whose document may stay.
        let IframeHandle::InProcess(frame) = &state.iframes.get(element).unwrap().handle else {
            panic!("expected an in-process frame");
        };
        assert!(frame.pipeline.update_due);
        if in_a_thread {
            std::thread::sleep(Duration::from_millis(50));
            assert_eq!(*log.lock().unwrap(), ["BeforeUnload"]);
            drop(asked);
            assert_eq!(wait_for(&log, 2), ["BeforeUnload", "released"]);
        }
    }
}

/// A held frame thread goes on before anything waits for its end: at a navigation of the
/// page, at its close, at the forced end, and at a navigation of the frame.
#[test]
fn a_held_frame_thread_is_released_before_its_unload() {
    use crate::content::message_dispatch::handle_message;

    for way in ["navigate", "close", "forced end", "frame"] {
        let (mut state, browser, _network) = page("<iframe id='f'></iframe>");
        let log = Log::default();
        let stub_log = Arc::clone(&log);
        let element = stub_frame(&mut state, "f", move |end| {
            want_prompt_and_log(&end, &stub_log);
        });
        let answering = answering(browser, [], [UnloadAnswer::Leave]);

        match way {
            "navigate" => send(&mut state, BrowserToContent::Navigate(url(NEXT))),
            "close" => assert!(!handle_message(BrowserToContent::Close, &mut state)),
            "forced end" => assert!(!handle_message(BrowserToContent::Shutdown, &mut state)),
            _ => navigate_iframe(&mut state, element, &url(NEXT)),
        }

        let lines = ["BeforeUnload", "released", "Unload"];
        assert_eq!(wait_for(&log, 3), lines, "{way}");
        let asked = usize::from(way != "forced end");
        assert_eq!(answering.prompts().len(), asked, "{way}");
    }
}

#[test]
fn stylesheet_publication_waits_for_the_old_frame_thread_to_exit() {
    let log = Log::default();
    let server = serve(&log);
    let (mut state, _browser, _process) = page_on_the_network("<iframe id=f></iframe>", &server);
    let (held, waiting) = crossbeam_channel::bounded(1);
    let (resume, ready) = crossbeam_channel::bounded(1);
    let old = stub_frame(&mut state, "f", move |end| {
        while let Ok(message) = end.recv_timeout(Duration::from_secs(20)) {
            match message {
                BrowserToIframe::BeforeUnload(answer) => {
                    answer.send(FrameAnswer::Continue).unwrap();
                }
                BrowserToIframe::Unload => {
                    held.send(()).unwrap();
                    ready.recv_timeout(Duration::from_secs(20)).unwrap();
                    return;
                }
                _ => {}
            }
        }
    });
    let observed = log.clone();
    let during = std::thread::spawn(move || {
        waiting.recv_timeout(Duration::from_secs(20)).unwrap();
        let before = observed.lock().unwrap().clone();
        resume.send(()).unwrap();
        before
    });
    navigate_iframe(&mut state, old, &server.join("/styled").unwrap());
    assert_eq!(during.join().unwrap(), ["GET /styled"]);
    assert_eq!(*log.lock().unwrap(), ["GET /styled", "GET /child.css"]);
}
