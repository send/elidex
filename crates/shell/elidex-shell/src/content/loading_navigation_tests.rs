//! Navigations of a document that is not completely loaded take the place of the
//! current session-history entry (HTML §7.2.4 *Location-object navigate* step 3,
//! §4.10.22.3 *form submission algorithm* step 25).

use elidex_navigation::DrainCoordinator;

use super::form_input::handle_form_submit;
use super::test_support::{
    base, build_test_content_state_with_url, entity, eval, serve_page, test_web_storage, url,
};
use super::ContentState;

const FIRST: &str = "https://example.com/first";
const LAST: &str = "https://example.com/last";
const NEXT: &str = "https://example.com/next";

/// History `[FIRST, base(), LAST]` with the cursor on `base()`, whose document is
/// `html`. What its scripts requested while it loaded is still pending.
fn in_the_middle(html: &str) -> ContentState {
    let (mut state, _browser) = build_test_content_state_with_url(html, base());
    let _ = state.pipeline.pump_host_turn();
    state.nav_controller.push(url(FIRST));
    state.nav_controller.push(base());
    state.nav_controller.push(url(LAST));
    state.nav_controller.commit_index(1);
    state
}

fn entries(state: &ContentState) -> Vec<&str> {
    (0..state.nav_controller.len())
        .map(|i| state.nav_controller.entry(i).unwrap().url.as_str())
        .collect()
}

/// A script, and the listeners and promise jobs that run up to the end of the
/// Window's `load`.
#[test]
fn a_navigation_while_loading_replaces_the_entry() {
    for script in [
        "GO",
        "document.addEventListener('DOMContentLoaded', () => { GO });",
        "window.addEventListener('load', () => { GO });",
        "window.addEventListener('pageshow', () => { GO });",
        "window.addEventListener('load', () => { Promise.resolve().then(() => { GO }); });",
    ] {
        for go in [
            "location.href = '/next'",
            "location.assign('/next')",
            "location.assign('#x')",
        ] {
            let script = script.replace("GO", go);
            let mut state = in_the_middle(&format!("<script>{script}</script>"));
            serve_page(&mut state, &url(NEXT), "<p>next</p>");

            let _ = DrainCoordinator::drain_synchronous_phase(&mut state);

            let target = base().join(if go.contains('#') { "#x" } else { "/next" });
            let target = target.unwrap();
            assert_eq!(state.pipeline.url.as_ref(), Some(&target), "{script}");
            assert_eq!(entries(&state), [FIRST, target.as_str(), LAST], "{script}");
        }
    }
}

/// A `Location` component setter replaces the entry while the document loads, and
/// pushes one after that.
#[test]
fn a_location_component_setter_replaces_only_while_loading() {
    let with_fragment = base().join("#x").unwrap();
    let set = "location.hash = 'x'";

    let mut state = in_the_middle(&format!("<script>{set}</script>"));
    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
    assert_eq!(state.pipeline.url.as_ref(), Some(&with_fragment));
    assert_eq!(entries(&state), [FIRST, with_fragment.as_str(), LAST]);

    let mut state = in_the_middle("<p>doc</p>");
    eval(&mut state.pipeline, set);
    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
    assert_eq!(state.pipeline.url.as_ref(), Some(&with_fragment));
    assert_eq!(
        entries(&state),
        [FIRST, base().as_str(), with_fragment.as_str()]
    );
}

/// The document of a navigation starts as not completely loaded, whatever the
/// document before it was.
#[test]
fn each_document_loads_on_its_own() {
    let mut state = in_the_middle("<p>doc</p>");
    serve_page(
        &mut state,
        &url(NEXT),
        "<script>location.assign('#x')</script>",
    );

    eval(&mut state.pipeline, "location.assign('/next')");
    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
    let replaced = format!("{NEXT}#x");
    assert_eq!(entries(&state), [FIRST, base().as_str(), &replaced]);

    let _ = state.pipeline.pump_host_turn();
    eval(&mut state.pipeline, "location.assign('#y')");
    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
    let pushed = format!("{NEXT}#y");
    assert_eq!(
        entries(&state),
        [FIRST, base().as_str(), &replaced, &pushed]
    );
}

/// A form submitted before and after the end of loading, with both methods.
#[test]
fn a_form_submission_while_loading_replaces_the_entry() {
    for (method, target) in [("get", "https://example.com/next?q=1"), ("post", NEXT)] {
        for loaded in [false, true] {
            let mut state = in_the_middle("<p>doc</p>");
            state.pipeline = crate::build_pipeline_interactive_shared(
                &format!(
                    "<form method={method} action=/next><input name=q value=1>\
                     <button id=b>go</button></form>"
                ),
                Some(base()),
                &state.pipeline.font_db,
                crate::DocumentInput::for_test(&state.pipeline.network_handle),
                state.pipeline.registry.clone(),
                None,
                Some(test_web_storage()),
                state.pipeline.viewport,
                crate::ipc::DeviceFacts::default(),
                crate::DocumentActivation::new(true).after_publication(),
                None,
            );
            if loaded {
                state.pipeline.run_initial_scripts();
                let _ = state.pipeline.pump_host_turn();
            }
            serve_page(&mut state, &url(target), "<p>next</p>");

            let button = entity(&state, "b");
            handle_form_submit(&mut state, button);

            let expected = if loaded {
                [FIRST, base().as_str(), target].map(String::from)
            } else {
                [FIRST, target, LAST].map(String::from)
            };
            assert_eq!(entries(&state), expected, "{method} {loaded}");
        }
    }
}

fn script_page(early: bool) -> crate::PipelineResult {
    let network = elidex_net::broker::NetworkHandle::mock_with_responses(
        [
            ("a", 404, "note('wrong')"),
            ("b", 200, "note('B'); throw 1"),
            ("c", 200, "note('C')"),
            ("d", 200, "note('X')"),
        ]
        .into_iter()
        .map(|(path, status, body)| {
            let at = base().join(path).unwrap();
            let mut response = super::document_network_tests::text_response(&at, body);
            response.status = status;
            response.headers[0].1 = "text/javascript".into();
            (at, Ok(response))
        })
        .collect(),
    );
    let html = r"<body><script>
        window.note = x => document.body.setAttribute('data-log',
            (document.body.getAttribute('data-log') || '') + x);
        function add(path) {
            const s = document.createElement('script');
            s.async = false;
            s.addEventListener('error', () => note('!'));
            s.addEventListener('load', () => note(path));
            s.setAttribute('src', path);
            document.body.appendChild(s);
        }
        if (EARLY) add('a');
        document.addEventListener('DOMContentLoaded', () => {
            note('D');
            add('b');
            Promise.resolve().then(() => add('c'));
        });
        window.addEventListener('load', () => { note('L'); add('d'); });
        window.addEventListener('pageshow', () => note('P'));
    </script>";
    crate::build_pipeline_interactive_shared(
        &html.replace("EARLY", if early { "true" } else { "false" }),
        Some(base()),
        elidex_text::FontDatabase::system(),
        crate::DocumentInput::for_test(&network),
        std::sync::Arc::new(crate::create_css_property_registry()),
        None,
        None,
        elidex_plugin::Size::new(800., 600.),
        crate::ipc::DeviceFacts::default(),
        crate::DocumentActivation::new(true),
        None,
    )
}

#[test]
fn inserted_script_delays_load_but_not_dom_content_loaded() {
    let mut page = script_page(true);
    let log = |p: &crate::PipelineResult| {
        super::test_support::probe_body_attr(p, "data-log").unwrap_or_default()
    };
    let first = page.network_handle.drain_events();
    assert_eq!(first.len(), 1);
    assert_eq!(log(&page), "");
    assert!(page.run_queued_tasks());
    assert_eq!(log(&page), "D");
    let _ = page.pump_host_turn();
    assert_eq!(log(&page), "D");
    assert!(!page.dom.is_completely_loaded(page.document));
    page.network_handle.rebuffer_events(first);
    for _ in 0..3 {
        let _ = page.pump_host_turn();
    }
    assert_eq!(log(&page), "D!BbCcLPXd");
    assert!(page.dom.is_completely_loaded(page.document));
}

#[test]
fn an_insertion_cannot_retract_an_already_queued_load() {
    let mut page = script_page(false);
    assert!(page.run_queued_tasks());
    assert_eq!(
        super::test_support::probe_body_attr(&page, "data-log").as_deref(),
        Some("DLP")
    );
    assert!(page.dom.is_completely_loaded(page.document));
    let _ = page.pump_host_turn();
    let _ = page.pump_host_turn();
    assert_eq!(
        super::test_support::probe_body_attr(&page, "data-log").as_deref(),
        Some("DLPBbCcXd")
    );
}

#[test]
fn deferred_script_runs_after_interactive_before_content_loaded() {
    use super::document_network_tests::text_response;
    use super::test_support::{probe_body_attr, send};
    use crate::ipc::BrowserToContent;
    use elidex_net::broker::NetworkHandle;
    use std::rc::Rc;

    let (mut state, _browser) = build_test_content_state_with_url("<body>", base());
    let page = base().join("deferred").unwrap();
    let at = page.join("later.js").unwrap();
    let html = r#"<body><script>
        const note = x => document.body.setAttribute('data-log',
            (document.body.getAttribute('data-log') || '') + x + ';');
        document.addEventListener('readystatechange', () => {
            note(document.readyState);
            Promise.resolve().then(() => note('micro'));
        });
        document.addEventListener('DOMContentLoaded', () => note('D'));
        window.addEventListener('message', () => note('M'));
        customElements.define('x-test', class extends HTMLElement {
            connectedCallback() { note('CE'); window.postMessage('later','*'); }
        });
        document.body.appendChild(document.createElement('x-test'));
        </script><script defer src="later.js"></script><script>note('inline')</script>"#;
    let mut response = text_response(&at, "note('defer-' + document.readyState)");
    response.headers[0].1 = "text/javascript".into();
    state.pipeline.network_handle = Rc::new(NetworkHandle::mock_with_responses(vec![
        (page.clone(), Ok(text_response(&page, html))),
        (at, Ok(response)),
    ]));
    send(&mut state, BrowserToContent::Navigate(page));
    assert_eq!(
        probe_body_attr(&state.pipeline, "data-log").as_deref(),
        Some("CE;inline;interactive;micro;defer-interactive;")
    );
    let _ = state.pipeline.pump_host_turn();
    assert_eq!(
        probe_body_attr(&state.pipeline, "data-log").as_deref(),
        Some("CE;inline;interactive;micro;defer-interactive;M;D;complete;micro;")
    );
}

#[test]
fn an_initial_sheet_listener_can_delay_load_without_interrupting_parsing() {
    use super::document_network_tests::text_response;
    use super::test_support::{probe_body_attr, send};
    use crate::ipc::BrowserToContent;
    use elidex_net::broker::NetworkHandle;
    use std::rc::Rc;

    let (mut state, _browser) = build_test_content_state_with_url("<body>", base());
    let page = base().join("sheet").unwrap();
    let html = r"<link id=style rel=stylesheet href=style.css><body><script>
        const note = x => document.body.setAttribute('data-log',
            (document.body.getAttribute('data-log') || '') + x);
        document.addEventListener('readystatechange', () => {
            if (document.readyState !== 'interactive') return;
            note('I');
            document.getElementById('style').addEventListener('load', () => {
                note('S');
                window.postMessage(1, '*');
                Promise.resolve().then(() => note('P'));
                const script = document.createElement('script');
                script.setAttribute('src','added.js');
                document.body.appendChild(script);
            });
        });
        window.addEventListener('message', () => note('M'));
        document.addEventListener('DOMContentLoaded', () => note('D'));
        window.addEventListener('load', () => note('L'));
    </script>";
    let css = page.join("style.css").unwrap();
    let mut sheet = text_response(&css, "body {color:red}");
    sheet.headers[0].1 = "text/css".into();
    let js = page.join("added.js").unwrap();
    let mut script = text_response(&js, "note('A')");
    script.headers[0].1 = "text/javascript".into();
    state.pipeline.network_handle = Rc::new(NetworkHandle::mock_with_responses(vec![
        (page.clone(), Ok(text_response(&page, html))),
        (css, Ok(sheet)),
        (js, Ok(script)),
    ]));
    send(&mut state, BrowserToContent::Navigate(page));
    let doc = &mut state.pipeline;
    let log = |p: &crate::PipelineResult| probe_body_attr(p, "data-log").unwrap();
    assert_eq!(log(doc), "ISP");
    assert!(doc.run_queued_tasks());
    assert_eq!(log(doc), "ISPMD");
    assert!(!doc.dom.is_completely_loaded(doc.document));
    let _ = doc.pump_host_turn();
    let _ = doc.pump_host_turn();
    assert_eq!(log(doc), "ISPMDAL");
}

#[test]
fn parser_async_runs_in_arrival_order_and_delays_only_load() {
    use super::document_network_tests::text_response;
    use super::test_support::{probe_body_attr, send};
    use crate::ipc::BrowserToContent;
    use elidex_net::broker::NetworkHandle;
    use std::rc::Rc;

    let (mut state, _browser) = build_test_content_state_with_url("<body>", base());
    let page = base().join("async").unwrap();
    let html = r#"<body><script>
        const note = x => document.body.setAttribute('data-log',
            (document.body.getAttribute('data-log') || '') + x);
        for (const id of ['a','b']) {
            document.getElementById(id).addEventListener('load', () => note(id));
        }
        document.addEventListener('DOMContentLoaded', () => note('D'));
        window.addEventListener('load', () => note('L'));
        </script><script async id=a src="a.js"></script>
        <script async defer id=b src="b.js"></script>
        <script defer src="c.js"></script><script>note('I')</script>"#;
    let script = |path: &str, body| {
        let at = page.join(path).unwrap();
        let mut response = text_response(&at, body);
        response.headers[0].1 = "text/javascript".into();
        (at, Ok(response))
    };
    state.pipeline.network_handle = Rc::new(NetworkHandle::mock_with_responses(vec![
        (page.clone(), Ok(text_response(&page, html))),
        script("a.js", "note('A')"),
        script("b.js", "note('B')"),
        script("c.js", "note('C')"),
    ]));
    send(&mut state, BrowserToContent::Navigate(page));
    let doc = &mut state.pipeline;
    let log = |p: &crate::PipelineResult| probe_body_attr(p, "data-log").unwrap();
    assert_eq!(log(doc), "IC");
    let mut answers = doc.network_handle.drain_events();
    assert_eq!(answers.len(), 2);
    let _ = doc.pump_host_turn();
    assert_eq!(log(doc), "ICD");
    doc.network_handle
        .rebuffer_events(vec![answers.pop().unwrap()]);
    let _ = doc.pump_host_turn();
    assert_eq!(log(doc), "ICDBb");
    doc.network_handle.rebuffer_events(answers);
    let _ = doc.pump_host_turn();
    let _ = doc.pump_host_turn();
    assert_eq!(log(doc), "ICDBbAaL");
    assert!(doc.dom.is_completely_loaded(doc.document));
}

#[test]
fn parser_async_errors_and_adoption_release_the_load_delay_once() {
    use super::document_network_tests::text_response;
    use super::test_support::{probe_attr, send};
    use crate::ipc::BrowserToContent;
    use elidex_net::broker::NetworkHandle;
    use std::rc::Rc;

    let (mut state, _browser) = build_test_content_state_with_url("<body>", base());
    let page = base().join("async-errors").unwrap();
    let html = r#"<!doctype html><body><div id=original></div><script>
        const output = document.getElementById('original');
        const note = x => output.setAttribute('data-log',
            (output.getAttribute('data-log') || '') + x + ';');
        for (const id of ['ok','fail','away','empty','bad']) {
            const script = document.getElementById(id);
            for (const type of ['load','error']) {
                script.addEventListener(type, () => note(id + type));
            }
        }
        window.addEventListener('load', () => note('window'));
        </script>
        <script async id=ok src="ok.js"></script>
        <script async id=fail src="fail.js"></script>
        <script async id=away src="away.js"></script>
        <script async id=empty src=""></script>
        <script async id=bad src="http://["></script>
        <script>
            document.getElementById('ok').remove();
            const other = new DOMParser().parseFromString('<body>', 'text/html');
            other.adoptNode(document.getElementById('away'));
            note('inline');
        </script>"#;
    let resource = |path: &str, status, source| {
        let at = page.join(path).unwrap();
        let mut response = text_response(&at, source);
        response.status = status;
        response.headers[0].1 = "text/javascript".into();
        (at, Ok(response))
    };
    state.pipeline.network_handle = Rc::new(NetworkHandle::mock_with_responses(vec![
        (page.clone(), Ok(text_response(&page, html))),
        resource("ok.js", 200, "note(document.currentScript.id); throw 1"),
        resource("fail.js", 404, "note('wrong')"),
        resource("away.js", 200, "note('wrong')"),
    ]));
    send(&mut state, BrowserToContent::Navigate(page));
    let doc = &mut state.pipeline;
    let log = |p: &crate::PipelineResult| probe_attr(p, "original", "data-log").unwrap_or_default();
    assert_eq!(log(doc), "inline;");
    let mut answers = doc.network_handle.drain_events();
    assert_eq!(answers.len(), 3);
    let last = answers.pop().unwrap();
    doc.network_handle.rebuffer_events(answers);
    let _ = doc.pump_host_turn();
    assert_eq!(log(doc), "inline;emptyerror;baderror;ok;okload;failerror;");
    assert!(!doc.dom.is_completely_loaded(doc.document));
    doc.network_handle.rebuffer_events(vec![last]);
    for _ in 0..3 {
        let _ = doc.pump_host_turn();
    }
    assert_eq!(
        log(doc),
        "inline;emptyerror;baderror;ok;okload;failerror;window;"
    );
    assert!(doc.dom.is_completely_loaded(doc.document));
    assert!(doc
        .dom
        .world()
        .get::<&elidex_ecs::ScriptLists>(doc.document)
        .unwrap()
        .as_soon_as_possible
        .is_empty());
}

#[test]
fn first_paint_and_dom_content_loaded_do_not_wait_for_async_responses() {
    use super::picture_tests::paints;
    use super::test_support::{build_test_content_state_with_network, probe_body_attr, send};
    use crate::ipc::BrowserToContent;
    use crate::net_test_support::client;
    use elidex_net::broker::spawn_network_process;
    use elidex_plugin::CssColor;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    const LIMIT: Duration = Duration::from_secs(5);
    const HTML: &str = r"<body><div style='width:99px;height:20px;background:red'></div>
        <script async id=a src='a.js'></script><script async defer id=b src='b.js'></script>
        <script>
        const note = x => document.body.setAttribute('data-log',
            (document.body.getAttribute('data-log') || '') + x);
        for (const id of ['a','b']) {
            document.getElementById(id).addEventListener('load', () => note(id));
        }
        document.addEventListener('DOMContentLoaded', () => note('D'));
        window.addEventListener('load', () => note('L'));
        note('I');
        </script>";

    fn respond(mut stream: TcpStream, mime: &str, body: &str) {
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    }

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let page = url(&format!("http://{}/", listener.local_addr().unwrap()));
    let (tx, rx) = mpsc::channel();
    let server = std::thread::spawn(move || {
        for incoming in listener.incoming().take(3) {
            let stream = incoming.unwrap();
            stream.set_read_timeout(Some(LIMIT)).unwrap();
            let mut lines = BufReader::new(&stream).lines();
            let request = lines.next().unwrap().unwrap();
            for line in lines {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            match request.split_whitespace().nth(1).unwrap() {
                "/" => respond(stream, "text/html", HTML),
                path => tx.send((path.to_owned(), stream)).unwrap(),
            }
        }
    });
    let process = spawn_network_process(client(true));
    let (mut state, _browser) =
        build_test_content_state_with_network("<body>", base(), &process.create_renderer_handle());
    send(&mut state, BrowserToContent::Navigate(page));
    let mut pending: std::collections::HashMap<_, _> =
        (0..2).map(|_| rx.recv_timeout(LIMIT).unwrap()).collect();
    server.join().unwrap();
    let doc = &mut state.pipeline;
    assert!(paints(&doc.display_list, CssColor::RED));
    let log = |p: &crate::PipelineResult| probe_body_attr(p, "data-log").unwrap();
    assert_eq!(log(doc), "I");
    let _ = doc.pump_host_turn();
    assert_eq!(log(doc), "ID");
    for (path, script, expected) in [
        ("/b.js", "note('B')", "IDBb"),
        ("/a.js", "note('A')", "IDBbAaL"),
    ] {
        assert!(!doc.dom.is_completely_loaded(doc.document));
        respond(pending.remove(path).unwrap(), "text/javascript", script);
        let start = Instant::now();
        while log(doc) != expected {
            assert!(start.elapsed() < LIMIT, "{}", log(doc));
            let _ = doc.pump_host_turn();
            std::thread::yield_now();
        }
    }
    let _ = doc.pump_host_turn();
    assert_eq!(log(doc), "IDBbAaL");
    assert!(doc.dom.is_completely_loaded(doc.document));
}
