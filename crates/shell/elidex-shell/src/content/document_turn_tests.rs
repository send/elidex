//! Every document takes the same turn (`PipelineResult::run_turn`): tasks and timers,
//! network events, workers' messages. The loops of the tab and of a frame's thread drive
//! these tests.

use std::rc::Rc;
use std::time::{Duration, Instant};

use elidex_ecs::Entity;
use elidex_net::broker::NetworkHandle;
use elidex_script_session::{DispatchEvent, HostDriver};

use super::event_loop::{idle_wait_timeout, pump_turn};
use super::iframe::{rescan_iframes_by_diff, IframeHandle};
use super::test_support::{
    base, build_test_content_state_with_network, entity, eval, iframe_entity, probe_body_attr, url,
};
use super::ContentState;
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};
use crate::task_turn::{SNAPSHOTS, TURN_BRACKETS};
use crate::PipelineResult;

const LIMIT: Duration = Duration::from_secs(20);

/// Defines `log`, which appends to the body's `data-log`.
const LOG: &str = "globalThis.log = (x) => document.body.setAttribute('data-log',
    (document.body.getAttribute('data-log') || '') + x + ';');";

fn answer(at: &str, body: &str) -> (url::Url, Result<elidex_net::Response, String>) {
    let at = url(at);
    let response = elidex_net::Response {
        status: 200,
        headers: vec![("content-type".into(), "text/html".into())],
        body: body.to_owned().into(),
        url: at.clone(),
        version: elidex_net::HttpVersion::H1,
        url_list: vec![at.clone()],
        encoded_size: None,
        status_message: std::borrow::Cow::Borrowed(&[]),
        is_redirect_tainted: false,
        checked_cors: None,
    };
    (at, Ok(response))
}

fn network(answers: Vec<(url::Url, Result<elidex_net::Response, String>)>) -> Rc<NetworkHandle> {
    Rc::new(NetworkHandle::mock_with_responses(answers))
}

fn frame(state: &mut ContentState) -> &mut PipelineResult {
    let element = iframe_entity(state);
    match &mut state.iframes.get_mut(element).unwrap().handle {
        IframeHandle::InProcess(frame) => &mut frame.pipeline,
        IframeHandle::OutOfProcess(_) => panic!("the frame has its own thread"),
    }
}

/// Runs turns of the loop until `done`.
pub(super) fn pump_until(
    state: &mut ContentState,
    what: &str,
    done: impl Fn(&ContentState) -> bool,
) {
    let deadline = Instant::now() + LIMIT;
    while !done(state) {
        assert!(Instant::now() < deadline, "{what}");
        assert!(pump_turn(state).is_continue());
    }
}

/// Runs the loops until the top document has logged one word of the timer of a document
/// and what its `work` `says`. `at` is the URL of the document in a frame; without it the
/// document is the top one. Both call `SAY` with their word.
fn assert_delivered(work: &str, says: &str, at: Option<&str>, own_thread: bool) {
    let script =
        |say: &str| format!("setTimeout(() => SAY('timer'), 0);{work}").replace("SAY", say);
    let mut answers = vec![answer("https://example.com/data", "x")];
    if let Some(at) = at {
        let script = script("(x => parent.postMessage(x, '*'))");
        answers.push(answer(at, &format!("<script>{script}</script>")));
    }
    let (mut state, _browser) =
        build_test_content_state_with_network("<body></body>", base(), &network(answers));
    eval(&mut state.pipeline, LOG);
    if let Some(at) = at {
        eval(
            &mut state.pipeline,
            &format!(
                "window.addEventListener('message', (e) => log(e.data));
                 const f = document.createElement('iframe');
                 f.src = '{at}';
                 document.body.appendChild(f);"
            ),
        );
        assert!(rescan_iframes_by_diff(&mut state));
        let entry = state.iframes.get(iframe_entity(&state)).unwrap();
        assert_eq!(
            matches!(entry.handle, IframeHandle::OutOfProcess(_)),
            own_thread
        );
    } else {
        eval(&mut state.pipeline, &script("log"));
    }

    let seen = |state: &ContentState| {
        let log = probe_body_attr(&state.pipeline, "data-log").unwrap_or_default();
        let mut words: Vec<_> = log.split_terminator(';').map(str::to_owned).collect();
        words.sort();
        words
    };
    pump_until(&mut state, "the timer runs", |state| {
        seen(state).contains(&"timer".to_owned())
    });
    pump_until(&mut state, "the work arrives", |state| {
        seen(state).len() >= 2
    });
    let mut expected = ["timer".to_owned(), says.to_owned()];
    expected.sort();
    assert_eq!(seen(&state), expected);
    state.iframes.destroy_all(&mut state.pipeline.dom);
}

const FETCH: &str =
    "fetch('https://example.com/data').then(() => SAY('answer'), () => SAY('failure'));";
const WORKER: &str = "globalThis.worker = new Worker('data:text/javascript,postMessage(1)');
    worker.onmessage = () => SAY('message');
    worker.onerror = () => SAY('error');";
const SAME_THREAD: Option<&str> = Some("https://example.com/child");
const OWN_THREAD: Option<&str> = Some("https://other.example/child");

#[test]
fn a_fetch_settles_at_top_level() {
    assert_delivered(FETCH, "answer", None, false);
}

#[test]
fn a_fetch_settles_in_a_frame_on_the_content_thread() {
    assert_delivered(FETCH, "answer", SAME_THREAD, false);
}

/// The handle of such a frame is disconnected, so its fetch settles with a failure.
#[test]
fn a_fetch_settles_in_a_frame_on_its_own_thread() {
    assert_delivered(FETCH, "failure", OWN_THREAD, true);
}

#[test]
fn a_message_of_a_worker_arrives_at_top_level() {
    assert_delivered(WORKER, "message", None, false);
}

#[test]
fn a_message_of_a_worker_arrives_in_a_frame_on_the_content_thread() {
    assert_delivered(WORKER, "message", SAME_THREAD, false);
}

#[test]
fn a_message_of_a_worker_arrives_in_a_frame_on_its_own_thread() {
    assert_delivered(WORKER, "message", OWN_THREAD, true);
}

/// Starts `RUN` in a callback of the network or of a worker.
const ON_ANSWER: &str = "fetch('/data').then(() => { RUN }, () => { RUN });";
const ON_MESSAGE: &str = "globalThis.worker = new Worker('data:text/javascript,postMessage(1)');
    worker.onmessage = () => { RUN };";
const ON_TIMER: &str = "setTimeout(() => { RUN }, 0);";

/// The parent's turn comes first in a loop turn. If it removes the frame, the work that
/// waits in the frame does not run.
#[test]
fn a_frame_that_the_turn_of_the_parent_removes_runs_no_script() {
    let mut wrong = Vec::new();
    for by in [ON_ANSWER, ON_MESSAGE] {
        for waiting in [ON_ANSWER, ON_MESSAGE, ON_TIMER] {
            for removes in [true, false] {
                let (mut state, _browser) = build_test_content_state_with_network(
                    "<body><iframe id=\"f\" srcdoc=\"<p></p>\"></iframe></body>",
                    base(),
                    &network(Vec::new()),
                );
                let element = entity(&state, "f");
                let run = if removes {
                    "document.getElementById('f').remove();"
                } else {
                    ""
                };
                eval(&mut state.pipeline, &by.replace("RUN", run));
                eval(
                    frame(&mut state),
                    &waiting.replace("RUN", "localStorage.setItem('ran', 'yes');"),
                );
                let deadline = Instant::now() + LIMIT;
                loop {
                    let parent_waits = state.pipeline.runtime.has_deliveries();
                    let runtime = &frame(&mut state).runtime;
                    let frame_waits =
                        runtime.has_deliveries() || runtime.has_due_timer(Instant::now());
                    if parent_waits && frame_waits {
                        break;
                    }
                    assert!(Instant::now() < deadline, "both have work");
                    std::thread::sleep(Duration::from_millis(1));
                }

                assert!(pump_turn(&mut state).is_continue());

                let case = format!("{by} / {waiting} / {removes}");
                assert_eq!(state.iframes.get(element).is_none(), removes, "{case}");
                let origin = base().origin().ascii_serialization();
                let ran = state.web_storage.local_get(&origin, "ran");
                if ran.is_none() != removes {
                    wrong.push(case);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The two documents of a page with a frame that has nothing to do.
const IDLE: &str = "<body><textarea></textarea>
    <iframe srcdoc=\"<body><textarea></textarea></body>\"></iframe></body>";

/// Resets both counters, runs one turn of the loop, and gives (baselines, brackets).
fn count_one_turn(state: &mut ContentState) -> (usize, usize) {
    SNAPSHOTS.with(|n| n.set(0));
    TURN_BRACKETS.with(|n| n.set(0));
    assert!(pump_turn(state).is_continue());
    (
        SNAPSHOTS.with(std::cell::Cell::get),
        TURN_BRACKETS.with(std::cell::Cell::get),
    )
}

/// The page after its first turns, and the browser's end of its channel, which the loop
/// needs.
fn idle_page() -> (
    ContentState,
    LocalChannel<BrowserToContent, ContentToBrowser>,
) {
    let (mut state, browser) =
        build_test_content_state_with_network(IDLE, base(), &network(Vec::new()));
    for _ in 0..3 {
        assert!(pump_turn(&mut state).is_continue());
    }
    (state, browser)
}

#[test]
fn an_idle_turn_takes_no_baseline_and_opens_no_bracket() {
    let (mut state, _browser) = idle_page();
    assert_eq!(count_one_turn(&mut state), (0, 0));

    // A document with an arrival opens one bracket, whichever document it is.
    eval(&mut state.pipeline, "fetch('/a').catch(() => {});");
    assert_eq!(count_one_turn(&mut state).1, 1);
    eval(frame(&mut state), "fetch('/b').catch(() => {});");
    assert_eq!(count_one_turn(&mut state).1, 1);

    assert_eq!(count_one_turn(&mut state), (0, 0));
}

/// What an event leaves queued runs, though nothing else happens on the page.
#[test]
fn what_an_event_queues_runs_on_an_idle_page() {
    let body = |pipeline: &PipelineResult| -> Entity { pipeline.dom.query_by_tag("body")[0] };
    for (work, word) in [
        (
            "window.addEventListener('unhandledrejection', (e) => {
                 e.preventDefault();
                 log('rejection');
             });
             globalThis.work = () => { Promise.reject(1); };",
            "rejection;",
        ),
        (
            "new MutationObserver(() => log('observer')).observe(document.body, { childList: true });
             globalThis.work = () => { document.body.appendChild(document.createElement('p')); };",
            "observer;",
        ),
        (
            "customElements.define('x-a', class extends HTMLElement {
                 connectedCallback() { log('reaction'); }
             });
             globalThis.work = () => { document.body.appendChild(document.createElement('x-a')); };",
            "reaction;",
        ),
    ] {
        for in_frame in [false, true] {
            let (mut state, _browser) = idle_page();
            {
                let pipeline = if in_frame {
                    frame(&mut state)
                } else {
                    &mut state.pipeline
                };
                eval(
                    pipeline,
                    &format!("{LOG}{work}document.body.addEventListener('start', () => work());"),
                );
                let mut start = DispatchEvent::new("start", body(pipeline));
                pipeline.dispatch_event(&mut start);
            }
            for _ in 0..2 {
                assert!(pump_turn(&mut state).is_continue());
            }
            let pipeline = if in_frame {
                frame(&mut state)
            } else {
                &mut state.pipeline
            };
            assert_eq!(
                probe_body_attr(pipeline, "data-log").as_deref(),
                Some(word),
                "in a frame: {in_frame}"
            );
        }
    }
}

/// A callback's change of the value of the field, which leaves the version of the
/// document as it was.
const SET_VALUE: &str = "document.getElementById('x').value = 'painted';";
/// A callback's change of the tree.
const ADD_TEXT: &str = "document.body.appendChild(document.createTextNode('painted'));";
/// The default family `serif` has no font on the Linux CI, and text without a font is not
/// painted.
const FIELD: &str = "<body><input id=x \
    style='font-family:Arial,Liberation Sans,DejaVu Sans,Noto Sans'></body>";
/// Controls whose state an arrival changes. The check box `d` differs from its default.
const CONTROLS: &str = "<body><form id=f><input type=checkbox id=c>\
    <input type=checkbox id=d checked></form>\
    <select id=s style='font-family:Arial,Liberation Sans,DejaVu Sans,Noto Sans'>\
    <option>One</option><option>Two</option></select>\
    <script>document.getElementById('d').checked = false</script></body>";

/// Runs `effect` in the callback `by` of the top document or of its frame, and says
/// whether the display list of that document has changed by the end of the loop turn
/// that runs it.
fn is_painted(by: &str, effect: &str, in_frame: bool) -> bool {
    is_painted_on(FIELD, by, effect, in_frame)
}

/// [`is_painted`] on another document than [`FIELD`].
fn is_painted_on(html: &str, by: &str, effect: &str, in_frame: bool) -> bool {
    let page = if in_frame {
        format!("<body><iframe srcdoc=\"{html}\"></iframe></body>")
    } else {
        html.to_owned()
    };
    let (mut state, _browser) =
        build_test_content_state_with_network(&page, base(), &network(Vec::new()));
    let document = |state: &mut ContentState| -> (String, f64) {
        let pipeline = if in_frame {
            frame(state)
        } else {
            &mut state.pipeline
        };
        (
            format!("{:?}", pipeline.display_list),
            pipeline.runtime.eval_f64("ran"),
        )
    };
    for _ in 0..3 {
        assert!(pump_turn(&mut state).is_continue());
    }
    let pipeline = if in_frame {
        frame(&mut state)
    } else {
        &mut state.pipeline
    };
    let run = format!("{effect} globalThis.ran = 1;");
    eval(
        pipeline,
        &format!("globalThis.ran = 0; {}", by.replace("RUN", &run)),
    );
    let (before, ran) = document(&mut state);
    assert_eq!(ran, 0.0);

    let deadline = Instant::now() + LIMIT;
    let after = loop {
        assert!(Instant::now() < deadline, "the callback runs");
        assert!(pump_turn(&mut state).is_continue());
        let (now, ran) = document(&mut state);
        if ran == 1.0 {
            break now;
        }
    };
    state.iframes.destroy_all(&mut state.pipeline.dom);
    before != after
}

#[test]
fn what_an_arrival_changes_in_a_frame_is_painted() {
    let mut wrong = Vec::new();
    for by in [ON_ANSWER, ON_MESSAGE] {
        for effect in [ADD_TEXT, SET_VALUE] {
            if !is_painted(by, effect, true) {
                wrong.push(format!("{by} / {effect}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_control_state_that_an_answer_sets_is_painted() {
    for (effect, painted) in [
        ("document.getElementById('c').checked = true;", true),
        ("document.getElementById('f').reset();", true),
        ("document.getElementById('s').selectedIndex = 1;", true),
        ("document.getElementById('s').selectedIndex = 0;", false),
        ("", false),
    ] {
        for in_frame in [false, true] {
            let got = is_painted_on(CONTROLS, ON_ANSWER, effect, in_frame);
            assert_eq!(got, painted, "{effect} in a frame: {in_frame}");
        }
    }
}

#[test]
fn a_value_that_an_arrival_sets_at_top_level_is_painted() {
    let mut wrong = Vec::new();
    for by in [ON_ANSWER, ON_MESSAGE] {
        if !is_painted(by, SET_VALUE, false) {
            wrong.push(by);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The document that a row looks at.
fn document(state: &mut ContentState, in_frame: bool) -> &mut PipelineResult {
    if in_frame {
        frame(state)
    } else {
        &mut state.pipeline
    }
}

/// What the page has stored under `key`. The frames of these pages have its origin, and
/// a write to the storage paints nothing.
fn stored(state: &ContentState, key: &str) -> String {
    let origin = base().origin().ascii_serialization();
    state
        .web_storage
        .local_get(&origin, key)
        .unwrap_or_default()
}

/// Defines `note`, which appends to the `log` in the storage.
const NOTE: &str = "globalThis.note = (x) => localStorage.setItem('log',
    (localStorage.getItem('log') || '') + x + ';');";

/// Waits until something has arrived for the document. Runs no turn.
fn wait_for_arrival(state: &mut ContentState, in_frame: bool) {
    let deadline = Instant::now() + LIMIT;
    while !document(state, in_frame).runtime.has_deliveries() {
        assert!(Instant::now() < deadline, "something arrives");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn one_turn(state: &mut ContentState) {
    assert!(pump_turn(state).is_continue());
}

/// A message that the frame sends to its parent arrives before the next generation of
/// the messages that the frame posts to itself.
#[test]
fn a_message_to_the_parent_arrives_before_the_next_generation_of_the_frame() {
    let (mut state, _browser) = idle_page();
    eval(
        &mut state.pipeline,
        "onmessage = () => localStorage.setItem('seen', String(localStorage.getItem('second')));",
    );
    // The end of the script runs message 0. The turn of the frame runs message 1.
    eval(
        frame(&mut state),
        "onmessage = (e) => {
             if (e.data === 0) postMessage(1, '*');
             if (e.data === 1) { parent.postMessage('first', '*'); postMessage(2, '*'); }
             if (e.data === 2) localStorage.setItem('second', 'yes');
         };
         postMessage(0, '*');
         fetch('/data').catch(() => {});",
    );
    assert!(frame(&mut state).runtime.has_deliveries());

    pump_until(&mut state, "both messages arrive", |state| {
        !stored(state, "seen").is_empty() && !stored(state, "second").is_empty()
    });
    assert_eq!(stored(&state, "seen"), "null");
}

#[test]
fn a_turn_with_arrivals_runs_one_generation_of_posted_messages() {
    for in_frame in [false, true] {
        let (mut state, _browser) = idle_page();
        eval(
            document(&mut state, in_frame),
            &format!(
                "{NOTE}
                 onmessage = (e) => {{
                     note(e.data);
                     if (e.data < 3) postMessage(e.data + 1, '*');
                 }};
                 globalThis.worker = new Worker('data:text/javascript,postMessage(1)');
                 worker.onmessage = () => {{ note('W'); postMessage('worker', '*'); }};"
            ),
        );
        wait_for_arrival(&mut state, in_frame);
        // The end of the script runs message 0.
        eval(
            document(&mut state, in_frame),
            "const answer = () => { note('A'); postMessage('answer', '*'); };
             fetch('/data').then(answer, answer);
             postMessage(0, '*');",
        );
        assert_eq!(stored(&state, "log"), "0;", "in a frame: {in_frame}");

        one_turn(&mut state);
        assert_eq!(stored(&state, "log"), "0;1;A;W;", "in a frame: {in_frame}");
        one_turn(&mut state);
        assert_eq!(
            stored(&state, "log"),
            "0;1;A;W;2;answer;worker;",
            "in a frame: {in_frame}"
        );
        one_turn(&mut state);
        assert_eq!(
            stored(&state, "log"),
            "0;1;A;W;2;answer;worker;3;",
            "in a frame: {in_frame}"
        );
    }
}

/// The message changes the tree, and the callback that posts it changes nothing.
#[test]
fn a_message_that_a_delivered_callback_posts_runs_in_the_next_turn_and_is_painted() {
    for in_frame in [false, true] {
        for by in [ON_ANSWER, ON_MESSAGE] {
            let case = format!("{by} / in a frame: {in_frame}");
            let (mut state, _browser) = idle_page();
            let run = by.replace("RUN", "note('callback'); postMessage(0, '*');");
            eval(
                document(&mut state, in_frame),
                &format!("{NOTE} onmessage = () => {{ note('message'); {ADD_TEXT} }}; {run}"),
            );
            wait_for_arrival(&mut state, in_frame);
            let painted =
                |state: &mut ContentState| format!("{:?}", document(state, in_frame).display_list);
            let wait = |state: &mut ContentState| idle_wait_timeout(state, Instant::now());
            let before = painted(&mut state);

            one_turn(&mut state);
            assert_eq!(stored(&state, "log"), "callback;", "{case}");
            assert_eq!(painted(&mut state), before, "{case}");
            assert!(document(&mut state, in_frame).runtime.has_queued_tasks());
            assert_eq!(wait(&mut state), Duration::ZERO, "{case}");

            one_turn(&mut state);
            assert_eq!(stored(&state, "log"), "callback;message;", "{case}");
            assert_ne!(painted(&mut state), before, "{case}");
            assert!(!document(&mut state, in_frame).runtime.has_queued_tasks());
            assert_ne!(wait(&mut state), Duration::ZERO, "{case}");
        }
    }
}

/// What a delivered callback causes, other than a posted message, arrives in the same
/// turn.
#[test]
fn what_a_delivered_callback_causes_arrives_in_the_same_turn() {
    let mut wrong = Vec::new();
    for (listen, run) in [
        ("", "indexedDB.open('db').onsuccess = () => note('caused');"),
        (
            "document.addEventListener('selectionchange', () => note(getSelection().rangeCount === 1 ? 'caused' : 'empty'));",
            "getSelection().collapse(document.body, 0);",
        ),
        (
            "customElements.define('x-a', class extends HTMLElement {
                 connectedCallback() { note('caused'); }
             });",
            "document.body.appendChild(document.createElement('x-a'));",
        ),
    ] {
        for by in [ON_ANSWER, ON_MESSAGE] {
            for in_frame in [false, true] {
                let (mut state, _browser) = idle_page();
                let run = by.replace("RUN", run);
                eval(
                    document(&mut state, in_frame),
                    &format!("{NOTE}{listen}{run}"),
                );
                wait_for_arrival(&mut state, in_frame);
                one_turn(&mut state);
                let log = stored(&state, "log");
                if log != "caused;" {
                    wrong.push(format!("{run} / in a frame: {in_frame}: {log}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A report of a rejection by the answer does not hold back the one by the worker's
/// message.
#[test]
fn the_rejections_of_both_deliveries_are_reported_in_the_same_turn() {
    for in_frame in [false, true] {
        let (mut state, _browser) = idle_page();
        eval(
            document(&mut state, in_frame),
            &format!(
                "{NOTE}
                 window.addEventListener('unhandledrejection', (e) => {{
                     e.preventDefault();
                     note(e.reason);
                 }});
                 {}",
                ON_MESSAGE.replace("RUN", "Promise.reject('worker');")
            ),
        );
        wait_for_arrival(&mut state, in_frame);
        eval(
            document(&mut state, in_frame),
            &ON_ANSWER.replace("RUN", "Promise.reject('answer');"),
        );
        one_turn(&mut state);
        assert_eq!(
            stored(&state, "log"),
            "answer;worker;",
            "in a frame: {in_frame}"
        );
    }
}

/// No children or callbacks can invalidate the screen on the constructor's behalf.
fn defined_turn(by: &str, succeeds: bool) {
    use crate::screen::check::SCREEN_PASSES;
    use elidex_custom_elements::{CEState, CustomElementState};
    use elidex_plugin::{ComputedStyle, Display};
    let (mut state, _browser) = build_test_content_state_with_network(
        "<style>x-box{display:block;width:20px;height:20px;background:red}x-box:defined{display:none}</style><body><x-box></x-box></body>",
        base(),
        &network(vec![answer("https://example.com/data", "x")]),
    );
    for _ in 0..3 {
        assert!(pump_turn(&mut state).is_continue());
    }
    let x = state.pipeline.dom.query_by_tag("x-box")[0];
    let version = |p: &PipelineResult| p.dom.inclusive_descendants_version(p.document);
    let before = version(&state.pipeline);
    let display = |p: &PipelineResult| p.dom.world().get::<&ComputedStyle>(x).unwrap().display;
    assert_eq!(display(&state.pipeline), Display::Block);
    let passes = SCREEN_PASSES.get();
    let fail = if succeeds { "" } else { "throw Error();" };
    let define = format!("customElements.define('x-box', class extends HTMLElement {{ constructor(){{ super(); {fail} }} connectedCallback(){{}} }}); globalThis.ran=1;");
    eval(
        &mut state.pipeline,
        &format!("globalThis.ran=0; {}", by.replace("RUN", &define)),
    );
    assert_eq!(state.pipeline.runtime.eval_f64("ran"), 0.0);
    let deadline = Instant::now() + LIMIT;
    while state.pipeline.runtime.eval_f64("ran") == 0.0 {
        assert!(Instant::now() < deadline, "{by}");
        assert!(pump_turn(&mut state).is_continue());
    }
    let expected = if succeeds {
        CEState::Custom
    } else {
        CEState::Failed
    };
    assert_eq!(
        state
            .pipeline
            .dom
            .world()
            .get::<&CustomElementState>(x)
            .unwrap()
            .state,
        expected
    );
    assert_eq!(
        display(&state.pipeline),
        if succeeds {
            Display::None
        } else {
            Display::Block
        },
        "{by}"
    );
    assert_eq!(SCREEN_PASSES.get() != passes, succeeds, "{by}");
    assert_eq!(version(&state.pipeline) != before, succeeds, "{by}");
}

#[test]
fn defined_after_timer() {
    // Timers already request paint. The document version must also advance.
    defined_turn("setTimeout(()=>{ RUN },0);", true);
}

#[test]
fn defined_after_fetch() {
    defined_turn("fetch('https://example.com/data').then(()=>{ RUN });", true);
}

#[test]
fn defined_after_worker_message() {
    defined_turn(ON_MESSAGE, true);
}

#[test]
fn failed_upgrade_keeps_the_picture_and_version() {
    for by in [
        "setTimeout(()=>{ RUN },0);",
        "fetch('https://example.com/data').then(()=>{ RUN });",
        ON_MESSAGE,
    ] {
        defined_turn(by, false);
    }
}

// CSSOM §7.2 step 5. The new element has joined the flat tree but the next
// rendering update has not happened. Report exceptions through the same channel
// as successful reads, even for a frame on its own thread.
const INSERT_AND_READ: &str = r"
    const readInserted = () => {
        const el = document.createElement('div');
        el.setAttribute('style', 'display: inline-block');
        document.body.appendChild(el);
        try { SAY(getComputedStyle(el).display); }
        catch (e) { SAY(e.name + ': ' + e.message); }
    };
";

#[test]
fn missing_style_read_in_timer() {
    assert_delivered(
        &format!("{INSERT_AND_READ} setTimeout(readInserted, 0);"),
        "inline-block",
        None,
        false,
    );
}

#[test]
fn missing_style_read_in_task_and_listener() {
    assert_delivered(
        &format!("{INSERT_AND_READ} readInserted();"),
        "inline-block",
        None,
        false,
    );
    assert_delivered(
        &format!(
            "{INSERT_AND_READ}
        window.addEventListener('probe', readInserted);
        window.dispatchEvent(new Event('probe'));"
        ),
        "inline-block",
        None,
        false,
    );
}

#[test]
fn missing_style_read_in_frame_timer() {
    for (at, own_thread) in [(SAME_THREAD, false), (OWN_THREAD, true)] {
        assert_delivered(
            &format!("{INSERT_AND_READ} setTimeout(readInserted, 0);"),
            "inline-block",
            at,
            own_thread,
        );
    }
}

/// A control of template contents is not painted, so a write to it asks for no paint.
#[test]
fn a_control_that_is_in_template_contents_is_no_input_of_the_paint() {
    let (mut state, _browser) =
        super::test_support::build_test_content_state("<div id=host></div><input id=shown>", "");
    eval(
        &mut state.pipeline,
        "document.getElementById('host').innerHTML = '<template><input></template>';
         globalThis.hidden = document.getElementById('host').firstChild.content.firstChild;",
    );
    for (control, changed) in [
        ("hidden", false),
        ("document.getElementById('shown')", true),
    ] {
        let before = state.pipeline.render_inputs();
        eval(&mut state.pipeline, &format!("{control}.value = 'typed';"));
        assert_eq!(state.pipeline.render_changed(&before), changed, "{control}");
    }
}
