//! The `load` event of an `<iframe>` element: synchronous for the initial
//! about:blank that the frame keeps (HTML §4.8.5), otherwise after the frame's
//! document has loaded (HTML §7.5.8 step 4).

use std::rc::Rc;
use std::time::{Duration, Instant};

use elidex_plugin::SecurityOrigin;

use super::event_loop::{idle_wait_timeout, pump_turn};
use super::iframe::{
    self, BrowserToIframe, IframeEntry, IframeHandle, IframeToBrowser, OutOfProcessIframe,
};
use super::test_support::{
    base, build_test_content_state_with_url, capture_routes, entity, eval, fire_frame_loads,
    forget_sends, probe_body_attr, serve_page, take_sends, url,
};
use super::ContentState;
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};
use crate::net_test_support::page_with_headers;

type Browser = LocalChannel<BrowserToContent, ContentToBrowser>;
type FrameEnd = LocalChannel<IframeToBrowser, BrowserToIframe>;

/// Defines `record`, which appends to the body's `data-log`, and `frame`, which
/// makes an `<iframe>` whose `load` records its id.
const SETUP: &str = "
    globalThis.record = (item) => document.body.setAttribute('data-log',
        (document.body.getAttribute('data-log') || '') + item + ';');
    globalThis.frame = (id) => {
        const f = document.createElement('iframe');
        f.id = id;
        f.addEventListener('load', () => record(id));
        return f;
    };";

fn page() -> (ContentState, Browser) {
    let (mut state, browser) = build_test_content_state_with_url("<body></body>", base());
    eval(&mut state.pipeline, SETUP);
    (state, browser)
}

fn log(state: &ContentState) -> String {
    probe_body_attr(&state.pipeline, "data-log").unwrap_or_default()
}

fn turn(state: &mut ContentState) {
    assert!(pump_turn(state).is_continue());
}

fn drain_frames(state: &mut ContentState) {
    state.iframes.drain_frames(&state.pipeline.dom, true);
}

/// Updates the document of the frame `a`, which then needs no update.
fn update_frame(state: &mut ContentState) {
    let element = entity(state, "a");
    let IframeHandle::InProcess(ip) = &mut state.iframes.get_mut(element).unwrap().handle else {
        panic!("expected an in-process frame");
    };
    ip.pipeline.update_frame();
}

/// Appends a frame `a` with `attribute` and registers its document.
fn append(state: &mut ContentState, attribute: &str) {
    eval(
        &mut state.pipeline,
        &format!("const a = frame('a'); a.{attribute}; document.body.appendChild(a);"),
    );
    assert!(iframe::rescan_iframes_by_diff(state));
}

fn remove_and_reinsert(state: &mut ContentState) {
    eval(
        &mut state.pipeline,
        "const e = document.getElementById('a'); e.remove(); document.body.appendChild(e);",
    );
}

/// Registers an entry for a new frame `a` whose thread is the returned end.
fn threaded_frame(state: &mut ContentState) -> (FrameEnd, crate::DocumentGeneration) {
    eval(
        &mut state.pipeline,
        "document.body.appendChild(frame('a'));",
    );
    let element = entity(state, "a");
    let generation = crate::DocumentGeneration::fresh();
    let (parent, child) = crate::ipc::channel_pair();
    let entry = IframeEntry {
        handle: IframeHandle::OutOfProcess(OutOfProcessIframe {
            generation,
            needs_animation_frame: false,
            frame_requested: None,
            admitted: false,
            sent_viewport: elidex_plugin::Size::ZERO,
            channel: parent,
            thread: None,
        }),
        navigable: state.pipeline.dom.iframe_navigable(element),
        loaded_src: None,
        loaded_srcdoc: None,
    };
    state
        .iframes
        .insert(element, entry, true, &mut state.pipeline);
    (child, generation)
}

fn report(child: &FrameEnd, generation: crate::DocumentGeneration) {
    child
        .send(IframeToBrowser::DocumentLoaded(generation))
        .unwrap();
}

fn frame_network(
    child: &url::Url,
    markup: &'static str,
    script: &'static str,
) -> Rc<elidex_net::broker::NetworkHandle> {
    use super::document_network_tests::text_response;
    let at = child.join("async.js").unwrap();
    let mut response = text_response(&at, script);
    response.headers[0].1 = "text/javascript".into();
    Rc::new(elidex_net::broker::NetworkHandle::mock_with_responses(
        vec![
            (child.clone(), Ok(text_response(child, markup))),
            (at, Ok(response)),
        ],
    ))
}

#[test]
fn a_frame_thread_queues_the_result_fetched_before_publication() {
    let parent = url("https://outer.example/");
    let child = base().join("child").unwrap();
    let (mut state, _browser) = build_test_content_state_with_url("<body></body>", parent);
    let network = frame_network(
        &child,
        r#"<script async src="async.js" id=a></script>
        <script>
        const note = x => parent.postMessage(x, '*');
        document.getElementById('a').addEventListener('load', () => note('element'));
        window.addEventListener('load', () => note('window'));
        note('inline');
        </script>"#,
        "note('async')",
    );
    state.pipeline.network_handle = Rc::clone(&network);
    eval(&mut state.pipeline, SETUP);
    eval(
        &mut state.pipeline,
        "window.addEventListener('message', e => record(e.data));",
    );
    append(&mut state, "src = 'https://example.com/child'");
    assert_eq!(
        crate::net_test_support::sent_requests(&network),
        [
            format!("GET {child}"),
            format!("GET {}", child.join("async.js").unwrap())
        ]
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    while !log(&state).contains("a;") {
        assert!(Instant::now() < deadline, "log: {}", log(&state));
        turn(&mut state);
    }
    turn(&mut state);
    assert_eq!(log(&state), "inline;async;element;window;a;");
    assert!(crate::net_test_support::sent_requests(&network).is_empty());
    state.iframes.destroy_all(&mut state.pipeline.dom);
}

#[test]
fn a_frame_thread_document_loads_after_its_initial_scripts() {
    let parent = url("https://outer.example/");
    let child = base().join("child").unwrap();
    let (mut state, _browser) = build_test_content_state_with_url("<body></body>", parent);
    serve_page(
        &mut state,
        &child,
        "<script>parent.postMessage('message', '*');</script>",
    );
    eval(&mut state.pipeline, SETUP);
    eval(
        &mut state.pipeline,
        "window.addEventListener('message', (e) => record(e.data));
         const f = frame('load'); f.src = 'https://example.com/child';
         document.body.appendChild(f);",
    );
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let element = entity(&state, "load");
    assert!(matches!(
        state.iframes.get(element).unwrap().handle,
        IframeHandle::OutOfProcess(_)
    ));

    let deadline = Instant::now() + Duration::from_secs(10);
    while !(log(&state).contains("load;") && log(&state).contains("message;")) {
        assert!(Instant::now() < deadline, "log: {}", log(&state));
        turn(&mut state);
    }
    for _ in 0..3 {
        turn(&mut state);
    }
    assert_eq!(log(&state), "message;load;");
    state.iframes.destroy_all(&mut state.pipeline.dom);
}

#[test]
fn the_initial_blank_loads_synchronously_and_only_once() {
    for attribute in ["id = 'a'", "src = 'about:blank'"] {
        let (mut state, _browser) = page();
        append(&mut state, attribute);
        assert_eq!(log(&state), "a;", "{attribute}");
        assert!(!state.iframes.has_finished_documents());
        turn(&mut state);
        turn(&mut state);
        assert_eq!(log(&state), "a;", "{attribute}");
    }
}

#[test]
fn a_navigated_frame_loads_in_the_next_turn() {
    let child = base().join("child").unwrap();
    for attribute in ["srcdoc = '<p>x</p>'", "src = '/child'"] {
        let (mut state, _browser) = page();
        state.pipeline.network_handle = page_with_headers(&child, &[], "<p>x</p>");
        append(&mut state, attribute);
        assert_eq!(log(&state), "", "{attribute}");
        turn(&mut state);
        assert_eq!(log(&state), "", "{attribute}");
        // Only the event that waits can shorten the wait.
        update_frame(&mut state);
        assert_eq!(
            idle_wait_timeout(&mut state, Instant::now()),
            Duration::ZERO
        );
        turn(&mut state);
        assert_eq!(log(&state), "a;", "{attribute}");
        turn(&mut state);
        assert_eq!(log(&state), "a;", "{attribute}");
    }
}

#[test]
fn a_frame_removed_before_the_turn_does_not_load() {
    let (mut state, _browser) = page();
    append(&mut state, "srcdoc = '<p>x</p>'");
    eval(
        &mut state.pipeline,
        "document.getElementById('a').remove();",
    );
    fire_frame_loads(&mut state);
    assert_eq!(log(&state), "");
}

#[test]
fn a_frame_loaded_again_before_the_turn_loads_only_the_new_document() {
    let (mut state, _browser) = page();
    append(&mut state, "srcdoc = '<p>x</p>'");
    eval(
        &mut state.pipeline,
        "document.getElementById('a').srcdoc = '<p>y</p>';",
    );
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    fire_frame_loads(&mut state);
    assert_eq!(log(&state), "a;");
    fire_frame_loads(&mut state);
    assert_eq!(log(&state), "a;");
}

#[test]
fn a_report_of_another_generation_does_not_load() {
    let (mut state, _browser) = page();
    let (child, generation) = threaded_frame(&mut state);
    report(&child, crate::DocumentGeneration::fresh());
    drain_frames(&mut state);
    fire_frame_loads(&mut state);
    assert_eq!(log(&state), "");
    report(&child, generation);
    drain_frames(&mut state);
    fire_frame_loads(&mut state);
    assert_eq!(log(&state), "a;");
}

#[test]
fn a_report_for_a_removed_and_reinserted_frame_does_not_load() {
    // The report is read after the removal, then before it.
    for drained_first in [false, true] {
        let (mut state, _browser) = page();
        let (child, generation) = threaded_frame(&mut state);
        report(&child, generation);
        if drained_first {
            drain_frames(&mut state);
        }
        remove_and_reinsert(&mut state);
        drain_frames(&mut state);
        fire_frame_loads(&mut state);
        assert_eq!(log(&state), "", "drained first: {drained_first}");
    }
}

#[test]
fn a_frame_thread_report_queued_before_a_reload_does_not_load() {
    let (mut state, _browser) = page();
    let (child, generation) = threaded_frame(&mut state);
    report(&child, generation);
    drain_frames(&mut state);
    // No thread is behind this end, so none would answer `BeforeUnload`.
    drop(child);
    eval(
        &mut state.pipeline,
        "document.getElementById('a').srcdoc = '<p>y</p>';",
    );
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    fire_frame_loads(&mut state);
    assert_eq!(log(&state), "a;");
}

#[test]
fn a_load_listener_that_removes_a_frame_suppresses_its_load() {
    let (mut state, _browser) = page();
    eval(
        &mut state.pipeline,
        "for (const id of ['a', 'b']) {
             const f = frame(id); f.srcdoc = '<p>x</p>'; document.body.appendChild(f);
         }
         for (const [own, other] of [['a', 'b'], ['b', 'a']]) {
             document.getElementById(own).addEventListener('load',
                 () => document.getElementById(other)?.remove());
         }",
    );
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    fire_frame_loads(&mut state);
    assert_eq!(log(&state), "a;");
}

/// A change that no document version records is painted in the turn of the
/// event, and an event that changes nothing paints nothing.
#[test]
fn a_change_made_by_a_load_listener_is_rendered_in_that_turn() {
    for (value, painted) in [("changed", 1), ("", 0)] {
        let (mut state, _browser) = page();
        // `record` writes an attribute, so this listener does not use it.
        eval(
            &mut state.pipeline,
            &format!(
                "const i = document.createElement('input'); document.body.appendChild(i);
                 const f = document.createElement('iframe'); f.id = 'a'; f.srcdoc = '<p>x</p>';
                 globalThis.loads = 0;
                 f.addEventListener('load', () => {{ loads += 1; i.value = '{value}'; }});
                 document.body.appendChild(f);"
            ),
        );
        assert!(iframe::rescan_iframes_by_diff(&mut state));
        state.page_changed();
        iframe::run_frame_turns(&mut state);
        forget_sends(&mut state);
        turn(&mut state);
        assert_eq!(state.pipeline.runtime.eval_string("String(loads)"), "1");
        assert_eq!(take_sends(&mut state), painted, "{value:?}");
    }
}

#[test]
fn shutting_down_the_frames_empties_the_queue() {
    let (mut state, _browser) = page();
    append(&mut state, "srcdoc = '<p>x</p>'");
    iframe::run_frame_turns(&mut state);
    assert!(state.iframes.has_finished_documents());
    state.iframes.destroy_all(&mut state.pipeline.dom);
    assert!(!state.iframes.has_finished_documents());
}

#[test]
fn a_navigation_in_a_frame_thread_reports_the_new_document_once() {
    let target = url("https://child.example/next");
    let network = frame_network(
        &target,
        r#"<link rel=stylesheet href=/next.css>
        <body><script async src="async.js" id=a></script><script>
        const note = x => document.body.setAttribute('data-log',
            (document.body.getAttribute('data-log') || '') + x);
        document.getElementById('a').addEventListener('load', () => note('E'));
        window.addEventListener('load', () => note('L'));
        note('I');
        </script>"#,
        "note('A')",
    );
    let (mut state, _browser) =
        build_test_content_state_with_url("<body></body>", url("https://child.example/"));
    let frame = &mut state.pipeline;
    let activation = crate::DocumentActivation::new(false);
    let (parent, child) = crate::ipc::channel_pair();

    iframe::thread::handle_navigate(
        frame,
        &target,
        activation,
        &child,
        &capture_routes().0,
        &SecurityOrigin::from_url(&base()),
        |url, viewport, grant, inputs, storage| {
            let candidate = crate::document_activation::prepare_url_with_handle(
                url,
                viewport,
                grant,
                inputs,
                Rc::clone(&network),
                std::sync::Arc::default(),
                storage,
            );
            assert_eq!(
                crate::net_test_support::sent_requests(&network),
                [format!("GET {url}")]
            );
            candidate
        },
    );

    assert_eq!(
        crate::net_test_support::sent_requests(&network),
        [
            "GET https://child.example/next.css",
            "GET https://child.example/async.js"
        ]
    );
    assert_eq!(frame.url.as_ref(), Some(&target));
    assert_eq!(probe_body_attr(frame, "data-log").as_deref(), Some("I"));
    iframe::run_frame_turn(frame);
    iframe::thread::report_document_load(frame, &child);
    iframe::run_frame_turn(frame);
    iframe::thread::report_document_load(frame, &child);
    let loaded: Vec<_> = std::iter::from_fn(|| parent.try_recv().ok())
        .filter_map(|message| match message {
            IframeToBrowser::DocumentLoaded(generation) => Some(generation),
            _ => None,
        })
        .collect();
    assert_eq!(loaded, [frame.generation]);
    assert_eq!(probe_body_attr(frame, "data-log").as_deref(), Some("IAEL"));
    assert!(crate::net_test_support::sent_requests(&network).is_empty());
}

#[test]
fn initial_blank_loads_do_not_run_the_parents_tasks_between_registrations() {
    let html = format!(
        r"<body><script>{SETUP}
        window.addEventListener('message', () => record('message'));
        for (const id of ['first', 'second']) {{
            const f = frame(id);
            if (id === 'first') f.addEventListener('load', () => {{
                Promise.resolve().then(() => record('promise'));
                window.postMessage('later', '*');
            }});
            document.body.appendChild(f);
        }}
        document.addEventListener('DOMContentLoaded', () => {{
            record('start');
            document.body.appendChild(frame('third'));
            record('end');
        }});
        </script>"
    );
    let (mut state, _browser) = build_test_content_state_with_url(&html, base());
    turn(&mut state);
    turn(&mut state);
    assert_eq!(log(&state), "first;promise;second;start;end;message;third;");
}

#[test]
fn lazy_blank_never_reports_and_its_replacement_reports_once_after_input() {
    let (mut state, _browser) = page();
    append(&mut state, "loading = 'lazy'; a.srcdoc = '<body>child'");
    assert!(state.iframes.has_lazy_pending());
    fire_frame_loads(&mut state);
    assert_eq!(log(&state), "");
    let frame = entity(&state, "a");
    state.pipeline.dom.set_attribute(frame, "loading", "eager");
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let IframeHandle::InProcess(ip) = &mut state.iframes.get_mut(frame).unwrap().handle else {
        panic!("expected a local child");
    };
    let child = &mut ip.pipeline;
    assert!(!child.dom.is_completely_loaded(child.document));
    let mut click = elidex_script_session::DispatchEvent::new("click", child.document);
    child.dispatch_event(&mut click);
    assert!(child.dom.is_completely_loaded(child.document));
    assert!(!state.iframes.has_finished_documents());
    turn(&mut state);
    assert_eq!(log(&state), "");
    turn(&mut state);
    assert_eq!(log(&state), "a;");
    turn(&mut state);
    assert_eq!(log(&state), "a;");
}

#[test]
fn a_child_message_precedes_its_load_even_when_the_parent_posts_during_parsing_completion() {
    for remove in [false, true] {
        let (mut state, _browser) = page();
        let html = format!(
            r#"<body><iframe id="a" src="https://child.example/page"></iframe>
            <script>{SETUP}
            const child = document.getElementById('a');
            child.addEventListener('load', () => record('load'));
            window.addEventListener('message', e => {{
                record(e.data);
                if ({remove} && e.data === 'child') child.remove();
            }});
            document.addEventListener('DOMContentLoaded', () => window.postMessage('self', '*'));
            </script>"#
        );
        let (parent, _network) = super::test_support::build_main_document(&html);
        state.pipeline = parent;
        serve_page(
            &mut state,
            &url("https://child.example/page"),
            "<script>parent.postMessage('child', '*')</script>",
        );
        iframe::scan_initial_iframes(&mut state);
        // Model a second frame blocking the parent until the first child
        // has sent both messages. Do not give the parent a task turn yet.
        let deadline = Instant::now() + Duration::from_secs(10);
        while !state.iframes.has_finished_documents() {
            assert!(Instant::now() < deadline);
            drain_frames(&mut state);
            std::thread::yield_now();
        }
        assert!(state.iframes.inbox.has_mail());
        turn(&mut state);
        turn(&mut state);
        let expected = if remove {
            "child;self;"
        } else {
            "child;self;load;"
        };
        assert_eq!(log(&state), expected);
        state.iframes.destroy_all(&mut state.pipeline.dom);
    }
}

#[test]
fn the_parent_waits_for_a_childs_delayed_script_response() {
    use super::document_network_tests::text_response;
    let (mut state, _browser) = page();
    let at = base().join("child").unwrap();
    let js = base().join("slow.js").unwrap();
    let html = r"<body><script>
        const s = document.createElement('script');
        s.setAttribute('src', 'slow.js');
        document.body.appendChild(s);
    </script>";
    let mut response = text_response(&js, "document.body.setAttribute('data-result','done')");
    response.headers[0].1 = "text/javascript".into();
    state.pipeline.network_handle = Rc::new(
        elidex_net::broker::NetworkHandle::mock_with_responses(vec![
            (at.clone(), Ok(text_response(&at, html))),
            (js, Ok(response)),
        ]),
    );
    append(&mut state, "src = '/child'");
    let frame = entity(&state, "a");
    let IframeHandle::InProcess(child) = &state.iframes.get(frame).unwrap().handle else {
        panic!("expected a local child");
    };
    let network = Rc::clone(&child.pipeline.network_handle);
    let events = network.drain_events();
    assert_eq!(events.len(), 1);
    turn(&mut state);
    turn(&mut state);
    assert_eq!(log(&state), "");
    network.rebuffer_events(events);
    for _ in 0..4 {
        turn(&mut state);
    }
    assert_eq!(log(&state), "a;");
}

#[test]
fn child_input_during_a_service_worker_wait_survives_a_refused_navigation() {
    use super::test_support::send;
    use super::unload_prompt_tests::answering;
    use crate::ipc::{ModifierState, MouseClickEvent, UnloadAnswer};
    use elidex_script_session::HostDriver;

    let html = r#"<style>body{margin:0}iframe{border:0;display:block}</style>
        <iframe id=a srcdoc="<body style='margin:0'><div style='height:100px'>x</div>
        <script>
            const note = s => document.body.setAttribute('data-click',
                (document.body.getAttribute('data-click') || '') + s);
            window.addEventListener('message', () => note('M'));
            document.addEventListener('click', () => {
                window.postMessage(1, '*');
                Promise.resolve().then(() => note('P'));
            });
        </script>"></iframe>
        <script>
            window.addEventListener('beforeunload', e => e.preventDefault());
            document.getElementById('a').addEventListener('load', () => {
                document.body.setAttribute('data-log',(document.body.getAttribute('data-log') || '') + 'a');
            });
        </script>"#;
    let (mut state, browser) = build_test_content_state_with_url(html, base());
    state.nav_controller.push(base());
    state.pipeline.runtime.seed_sw_client(Some(base()), &[]);
    let point = elidex_plugin::Point::new(15., 15.);
    let click = BrowserToContent::MouseClick(MouseClickEvent {
        point,
        client_point: point.to_f64(),
        button: 0,
        mods: ModifierState::default(),
        placement_seq: 0,
    });
    let next = BrowserToContent::Navigate(base().join("next").unwrap());
    // The first navigation sees no activation. The click activates the
    // parent, and declining the second navigation also cancels the first.
    let answers = answering(browser, [click, next], [UnloadAnswer::Stay]);
    send(&mut state, BrowserToContent::Reload);
    let (_browser, got) = answers.finish();
    assert_eq!(super::unload_prompt_tests::prompts(&got).len(), 1);
    let frame = entity(&state, "a");
    let IframeHandle::InProcess(child) = &state.iframes.get(frame).unwrap().handle else {
        panic!("expected a local child");
    };
    assert_eq!(
        probe_body_attr(&child.pipeline, "data-click").as_deref(),
        Some("PM")
    );
    assert!(child
        .pipeline
        .dom
        .is_completely_loaded(child.pipeline.document));
    assert_eq!(log(&state), "");
    for _ in 0..3 {
        turn(&mut state);
    }
    assert_eq!(log(&state), "a");
}

#[test]
fn frame_loads_run_jobs_between_listeners_and_leave_posts_for_the_next_drain() {
    let (mut state, _browser) = page();
    eval(
        &mut state.pipeline,
        "window.addEventListener('message', e => record(e.data));
         for (const id of ['a', 'b']) {
             const f = frame(id);
             f.srcdoc = '<p>x</p>';
             f.addEventListener('load', () => {
                 window.postMessage(id + 'M', '*');
                 Promise.resolve().then(() => record(id + 'P'));
             });
             document.body.appendChild(f);
         }",
    );
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    fire_frame_loads(&mut state);
    assert_eq!(log(&state), "a;aP;b;bP;");
    assert!(state.pipeline.run_queued_tasks());
    assert_eq!(log(&state), "a;aP;b;bP;aM;bM;");
}
