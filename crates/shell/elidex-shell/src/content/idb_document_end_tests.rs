//! The end of a document in the shell: what of IndexedDB is left for the next one, and
//! that nothing of its script is.
//!
//! A new document has a new `Vm`, which is what keeps the globals and the keys of the
//! last one from it. A change that adds a way to replace the document adds the test that
//! pins this for that way, in the same PR.

use elidex_indexeddb::IdbBackend;
use elidex_script_session::HostDriver;
use std::rc::Rc;

use super::event_loop::pump_turn;
use super::iframe::rescan_iframes_by_diff;
use super::iframe::IframeHandle;
use super::navigation::{handle_navigate, HistoryCursorOp};
use super::test_support::{
    base, build_test_content_state_with_url, drain_browser, eval, iframe_entity, probe_body_attr,
    serve_page, url,
};
use super::ContentState;
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};
use crate::PipelineResult;

type Browser = LocalChannel<BrowserToContent, ContentToBrowser>;

/// Defines `note`, which appends to the `log` in the storage.
const NOTE: &str = "globalThis.note = (x) => localStorage.setItem('log',
    (localStorage.getItem('log') || '') + x + ';');";

/// Opens `d` at version 1 and keeps the connection.
const HOLD: &str = "const r = indexedDB.open('d', 1);
    r.onsuccess = () => {
        globalThis.db = r.result;
        db.onversionchange = () => note('A versionchange');
        note('A open');
    };";

const OPEN_2: &str = "const r2 = indexedDB.open('d', 2);
    r2.onupgradeneeded = (e) => note('upgradeneeded ' + e.oldVersion);
    r2.onblocked = () => note('blocked');
    r2.onsuccess = () => note('success');
    r2.onerror = () => note('error');";

/// A page of `html` whose documents get `backend`.
fn page(html: &str) -> (ContentState, Browser, Rc<IdbBackend>) {
    let (mut state, browser) = build_test_content_state_with_url(html, base());
    state.nav_controller.push(base());
    let backend = Rc::new(IdbBackend::open_in_memory().unwrap());
    install(&mut state.pipeline, &backend);
    (state, browser, backend)
}

fn install(pipeline: &mut PipelineResult, backend: &Rc<IdbBackend>) {
    pipeline.runtime.install_idb_backend(Rc::clone(backend));
}

fn turns(state: &mut ContentState) {
    for _ in 0..5 {
        assert!(pump_turn(state).is_continue());
    }
}

/// The page navigates to an empty page of the same origin.
fn navigate(state: &mut ContentState) {
    let next = url("https://example.com/next");
    serve_page(state, &next, "<body></body>");
    assert!(handle_navigate(state, &next, HistoryCursorOp::Push, None));
    assert_eq!(state.pipeline.url.as_ref(), Some(&next));
}

fn noted(state: &ContentState) -> String {
    let origin = base().origin().ascii_serialization();
    let log = state.web_storage.local_get(&origin, "log");
    log.unwrap_or_default()
}

/// The names and new versions of the `versionchange` requests that the browser has got.
fn announced(browser: &Browser) -> Vec<(String, Option<u64>)> {
    std::iter::from_fn(|| browser.try_recv().ok())
        .filter_map(|message| match message {
            ContentToBrowser::IdbVersionChangeRequest {
                db_name,
                new_version,
                ..
            } => Some((db_name, new_version)),
            _ => None,
        })
        .collect()
}

/// S-next-open: a connection ends with its document.
#[test]
fn an_open_in_the_next_document_is_not_blocked() {
    let (mut state, _browser, backend) = page("<body></body>");
    eval(&mut state.pipeline, &format!("{NOTE}{HOLD}"));
    navigate(&mut state);
    install(&mut state.pipeline, &backend);
    eval(&mut state.pipeline, &format!("{NOTE}{OPEN_2}"));
    turns(&mut state);
    assert_eq!(noted(&state), "A open;upgradeneeded 1;success;");
}

/// S-same-script and S-earlier-script: without a navigation the connection blocks the
/// open, also one of a later script.
#[test]
fn an_open_in_the_same_document_is_blocked() {
    let same = format!("{HOLD} r.addEventListener('success', () => {{ {OPEN_2} }});");
    for scripts in [&[same.as_str()][..], &[HOLD, OPEN_2]] {
        let (mut state, _browser, _backend) = page("<body></body>");
        eval(&mut state.pipeline, NOTE);
        for script in scripts {
            eval(&mut state.pipeline, script);
        }
        turns(&mut state);
        assert_eq!(
            noted(&state),
            "A open;A versionchange;blocked;",
            "{scripts:?}"
        );
    }
}

/// S-doc-end-notice: a deletion that waited behind another request until the end of the
/// document is announced then.
#[test]
fn a_deletion_at_the_end_of_the_document_is_announced() {
    let (mut state, browser, backend) = page("<body></body>");
    eval(&mut state.pipeline, &format!("{NOTE}{HOLD}"));
    eval(
        &mut state.pipeline,
        "indexedDB.open('d', 2); indexedDB.deleteDatabase('d');",
    );
    turns(&mut state);
    assert_eq!(
        announced(&browser).last(),
        Some(&("d".to_owned(), Some(2))),
        "control"
    );

    navigate(&mut state);

    assert_eq!(announced(&browser), [("d".to_owned(), None)]);
    assert_eq!(backend.get_version("d").unwrap(), None);
}

fn frame(state: &mut ContentState) -> &mut PipelineResult {
    let element = iframe_entity(state);
    match &mut state.iframes.get_mut(element).unwrap().handle {
        IframeHandle::InProcess(frame) => &mut frame.pipeline,
        IframeHandle::OutOfProcess(_) => panic!("expected an in-process frame"),
    }
}

const FRAME: &str = "<body><iframe srcdoc='<p>'></iframe></body>";

/// S-frame-queue: a deletion that a frame asks for in `unload` is done. The browser is not
/// told of it: nothing carries what the document of a frame queues for others
/// (`#11-storage-broadcast-per-document-recipient`).
#[test]
fn a_deletion_in_the_unload_of_a_frame_is_done() {
    let (mut state, browser, backend) = page(FRAME);
    install(frame(&mut state), &backend);
    eval(
        frame(&mut state),
        "indexedDB.open('f', 1).onsuccess = (e) => { globalThis.db = e.target.result; };
         window.addEventListener('unload', () => { indexedDB.deleteDatabase('f'); });",
    );
    assert_eq!(backend.get_version("f").unwrap(), Some(1), "control");
    turns(&mut state);
    drain_browser(&browser);

    navigate(&mut state);

    assert_eq!(backend.get_version("f").unwrap(), None);
    assert_eq!(announced(&browser), []);
}

#[test]
fn a_put_requested_during_beforeunload_only_runs_if_the_document_stays() {
    for stay in [false, true] {
        let (mut state, _browser, backend) = page("<body></body>");
        eval(
            &mut state.pipeline,
            "const r = indexedDB.open('d', 1);
             r.onupgradeneeded = () => r.result.createObjectStore('s');
             r.onsuccess = () => { globalThis.db = r.result; };
             window.addEventListener('beforeunload', () => {
                 db.transaction('s', 'readwrite').objectStore('s').put('value', 1);
                 document.body.setAttribute('requested', 'yes');
             });",
        );
        let count = || elidex_indexeddb::ops::count(&backend, "d", "s", None).unwrap();
        let _ = state.pipeline.fire_beforeunload();
        assert_eq!(
            probe_body_attr(&state.pipeline, "requested").as_deref(),
            Some("yes")
        );
        assert_eq!(count(), 0);
        if stay {
            assert!(pump_turn(&mut state).is_continue());
        } else {
            let _ = state.pipeline.unload();
        }
        assert_eq!(count(), u64::from(stay));
    }
}

/// Leaves a mark and a key in the globals.
const MARK: &str = "globalThis.mark = 1;
    crypto.subtle.generateKey({ name: 'HMAC', hash: 'SHA-256' }, true, ['sign'])
        .then((key) => { globalThis.key = key; });";

/// The types of what [`MARK`] leaves.
fn marks(pipeline: &mut PipelineResult) -> String {
    eval(
        pipeline,
        "document.body.setAttribute('marks', typeof mark + ' ' + typeof key);",
    );
    probe_body_attr(pipeline, "marks").unwrap()
}

/// S-pin: the next document of a tab does not see the globals of the last.
#[test]
fn a_navigation_leaves_no_global() {
    let (mut state, _browser, _backend) = page("<body></body>");
    eval(&mut state.pipeline, MARK);
    assert_eq!(marks(&mut state.pipeline), "number object", "control");
    navigate(&mut state);
    assert_eq!(marks(&mut state.pipeline), "undefined undefined");
}

/// S-pin, for the next document of a frame.
#[test]
fn a_new_document_of_a_frame_has_no_global_of_the_last() {
    let (mut state, _browser, _backend) = page(FRAME);
    eval(frame(&mut state), MARK);
    assert_eq!(marks(frame(&mut state)), "number object", "control");
    eval(
        &mut state.pipeline,
        "document.querySelector('iframe').srcdoc = '<b>';",
    );
    rescan_iframes_by_diff(&mut state);
    assert_eq!(marks(frame(&mut state)), "undefined undefined");
}

/// S-pin: two documents that are there at once do not see each other's globals.
#[test]
fn two_pipelines_share_no_global() {
    let mut first = crate::build_pipeline_interactive("<body></body>", "");
    let mut second = crate::build_pipeline_interactive("<body></body>", "");
    eval(&mut first, MARK);
    assert_eq!(marks(&mut first), "number object", "control");
    assert_eq!(marks(&mut second), "undefined undefined");
}

/// S-e2e: what one script makes, the next one uses.
#[test]
fn objects_are_usable_in_the_next_script() {
    for (make, read, want) in [
        (
            MARK,
            "seen(key.type + ' ' + key.algorithm.name)",
            "secret HMAC",
        ),
        (
            "globalThis.memory = new WebAssembly.Memory({ initial: 1 });
             new Uint8Array(memory.buffer)[0] = 5;",
            "seen(memory.buffer.byteLength + ' ' + new Uint8Array(memory.buffer)[0])",
            "65536 5",
        ),
        (
            "const r = indexedDB.open('d', 1);
             r.onupgradeneeded = () => r.result.createObjectStore('s').put('v', 1);
             r.onsuccess = () => { globalThis.db = r.result; };",
            "db.transaction('s').objectStore('s').get(1).onsuccess =
                 (e) => seen(e.target.result);",
            "v",
        ),
    ] {
        let mut pipeline = crate::build_pipeline_interactive("<body></body>", "");
        eval(
            &mut pipeline,
            "globalThis.seen = (x) => document.body.setAttribute('seen', x);",
        );
        eval(&mut pipeline, make);
        eval(&mut pipeline, read);
        assert_eq!(
            probe_body_attr(&pipeline, "seen").as_deref(),
            Some(want),
            "{make}"
        );
    }
}

/// S-e2e: also from a timer.
#[test]
fn a_key_is_usable_in_a_timer() {
    let mut pipeline = crate::build_pipeline_interactive("<body></body>", "");
    eval(&mut pipeline, MARK);
    eval(
        &mut pipeline,
        "setTimeout(() => document.body.setAttribute('seen', key.type), 0);",
    );
    assert_eq!(probe_body_attr(&pipeline, "seen"), None, "control");
    assert_eq!(pipeline.drain_timers().len(), 1);
    assert_eq!(
        probe_body_attr(&pipeline, "seen").as_deref(),
        Some("secret")
    );
}
