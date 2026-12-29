//! An answer with status 204 or 205 makes no document (HTML §7.4.5 *attempt to populate
//! the history entry's document*, step 5.6): the navigable keeps the one it has.

use std::rc::Rc;
use std::sync::Arc;

use elidex_plugin::SecurityOrigin;

use super::error_document_tests::{
    click, default_viewport, entries, in_the_middle, sent, EntryPoint, FIRST, LAST, MISSING,
};
use super::iframe::{self, IframeHandle};
use super::iframe_error_document_tests::{error_document, load_frame, load_frame_with, observed};
use super::test_support::{
    base, build_test_content_state_with_url, capture_routes, entity, eval, fire_frame_loads,
    in_process_entry, probe_body_attr, send, serve_page, settle, test_web_storage, url,
};
use super::ContentState;
use crate::ipc::BrowserToContent;
use crate::net_test_support::{sent_requests, status_handle, REFUSING_HEADERS};

const NO_DOCUMENT: [u16; 2] = [204, 205];

/// Logs its `beforeunload` and `unload` in the storage of its origin.
const LOGGING: &str = r#"<a id="link" style="display: block" href="/x">next</a>
    <form action="/x" method="post"><button id="post">post</button></form>
    <script>
    globalThis.kept = 'kept';
    for (const type of ['beforeunload', 'unload'])
        window.addEventListener(type, () =>
            localStorage.setItem('log', (localStorage.getItem('log') || '') + type + ';'));
    </script>"#;

/// Each way to navigate the top level. The document was asked, and nothing else happens.
#[test]
fn an_answer_without_a_document_leaves_the_page() {
    let cases: [(EntryPoint, &str); 7] = [
        (
            ("address bar", |s| {
                send(s, BrowserToContent::Navigate(url(MISSING)));
            }),
            MISSING,
        ),
        (("link", |s| click(s, "link")), MISSING),
        (("form post", |s| click(s, "post")), MISSING),
        (
            ("location", |s| {
                eval(&mut s.pipeline, "location.href = '/x'");
            }),
            MISSING,
        ),
        (
            ("replace", |s| {
                eval(&mut s.pipeline, "location.replace('/x')");
            }),
            MISSING,
        ),
        (
            ("reload", |s| send(s, BrowserToContent::Reload)),
            "https://example.com/",
        ),
        (("back", |s| send(s, BrowserToContent::GoBack)), FIRST),
    ];
    for status in NO_DOCUMENT {
        for ((name, start), requested) in cases {
            let name = format!("{name}, {status}");
            let (mut state, browser) = in_the_middle(LOGGING);
            let network = status_handle(status, &url(requested), &[], "<p>body</p>");
            state.pipeline.network_handle = Rc::clone(&network);

            start(&mut state);
            settle(&mut state);

            assert_eq!(sent_requests(&network).len(), 1, "{name}");
            assert_eq!(
                state.pipeline.runtime.eval_string("globalThis.kept"),
                "kept",
                "{name}"
            );
            assert!(!state.pipeline.is_destroyed(), "{name}");
            let origin = base().origin().ascii_serialization();
            assert_eq!(
                state.web_storage.local_get(&origin, "log").as_deref(),
                Some("beforeunload;"),
                "{name}"
            );
            assert_eq!(state.pipeline.url, Some(base()), "{name}");
            assert_eq!(entries(&state), [FIRST, base().as_str(), LAST], "{name}");
            assert_eq!(state.nav_controller.current_index(), 1, "{name}");
            let sent = sent(&browser);
            assert!(sent.urls.is_empty(), "{name}: {:?}", sent.urls);
            assert!(sent.titles.is_empty(), "{name}: {:?}", sent.titles);
            assert!(sent.failed.is_empty(), "{name}: {:?}", sent.failed);
        }
    }
}

/// The page that stays can navigate again.
#[test]
fn the_page_navigates_after_an_answer_without_a_document() {
    let (mut state, _browser) = in_the_middle(LOGGING);
    state.pipeline.network_handle = status_handle(204, &url(MISSING), &[], "");
    click(&mut state, "link");
    settle(&mut state);
    serve_page(&mut state, &url(MISSING), "<p>next</p>");

    click(&mut state, "link");
    settle(&mut state);

    assert_eq!(state.pipeline.url, Some(url(MISSING)));
    assert_eq!(entries(&state), [FIRST, base().as_str(), MISSING]);
}

/// The first load of a tab: there is no document to keep.
#[test]
fn a_first_load_answered_without_a_document_sends_nothing() {
    for status in NO_DOCUMENT {
        let (browser, content) = crate::ipc::channel_pair();
        let state = super::load_initial_document(
            super::BrowserChannel::new(content, Box::new(|| {})),
            &status_handle(status, &url(MISSING), &[], ""),
            Arc::new(elidex_net::CookieJar::new()),
            test_web_storage(),
            &url(MISSING),
            default_viewport(),
        );
        assert!(state.is_none(), "{status}");
        assert!(browser.try_recv().is_err(), "{status}");
    }
}

fn parent() -> ContentState {
    build_test_content_state_with_url("<body></body>", base()).0
}

/// The value of `kept` in the frame's script state.
fn frame_state(state: &mut ContentState) -> String {
    let element = entity(state, "f");
    let IframeHandle::InProcess(frame) = &mut state.iframes.get_mut(element).unwrap().handle else {
        panic!("expected an in-process frame");
    };
    frame
        .pipeline
        .runtime
        .eval_string("String(globalThis.kept)")
}

/// The first load of a frame: the initial about:blank stays, the element gets no `load`,
/// and the same `src` is not loaded again.
#[test]
fn a_frame_answered_without_a_document_keeps_its_initial_document() {
    for status in NO_DOCUMENT {
        let mut state = parent();
        let network = status_handle(status, &url(MISSING), &[], "<p>body</p>");
        state.pipeline.network_handle = Rc::clone(&network);

        load_frame(&mut state, MISSING);

        let (log, origin, shown) = observed(&state);
        assert_eq!(log, None, "{status}");
        assert_eq!(origin, base().origin().ascii_serialization(), "{status}");
        assert_eq!(shown.as_deref(), Some("about:blank"), "{status}");
        assert!(!state.iframes.has_finished_documents(), "{status}");
        assert_eq!(sent_requests(&network), [format!("GET {MISSING}")]);
        assert!(!iframe::rescan_iframes_by_diff(&mut state), "{status}");
        assert!(sent_requests(&network).is_empty(), "{status}");
    }
}

/// A frame that shows a document keeps it, with its script state, for a new `src` and for
/// a navigation by name.
#[test]
fn a_frame_keeps_its_document_for_an_answer_without_one() {
    let first = url("https://example.com/frame");
    for status in NO_DOCUMENT {
        for by_src in [true, false] {
            let mut state = parent();
            serve_page(
                &mut state,
                &first,
                "<script>
                 globalThis.kept = 'kept';
                 window.addEventListener('unload', () => { kept = 'unloaded'; });
                 </script>",
            );
            load_frame_with(&mut state, first.as_str(), "f.id = 'f';");
            assert_eq!(frame_state(&mut state), "kept");
            let generation = in_process_entry(&state).pipeline.generation;
            let network = status_handle(status, &url(MISSING), &[], "");
            state.pipeline.network_handle = Rc::clone(&network);

            if by_src {
                eval(
                    &mut state.pipeline,
                    "document.getElementById('f').src = '/x'",
                );
                iframe::rescan_iframes_by_diff(&mut state);
            } else {
                let element = entity(&state, "f");
                iframe::navigate_iframe(&mut state, element, &url(MISSING));
            }
            fire_frame_loads(&mut state);

            assert_eq!(sent_requests(&network), [format!("GET {MISSING}")]);
            assert_eq!(frame_state(&mut state), "kept", "{status}");
            let frame = &in_process_entry(&state).pipeline;
            assert_eq!(frame.generation, generation, "{status}");
            assert_eq!(frame.url.as_ref(), Some(&first), "{status}");
            assert_eq!(
                probe_body_attr(&state.pipeline, "data-log").as_deref(),
                Some("load;"),
                "the load of the first document only"
            );
            assert!(!iframe::rescan_iframes_by_diff(&mut state), "{status}");
        }
    }
}

/// A refusal to be framed comes before the status (step 5.4 before step 5.6).
#[test]
fn a_frame_refused_by_a_no_content_answer_shows_an_error_document() {
    for header in REFUSING_HEADERS {
        let mut state = parent();
        state.pipeline.network_handle = status_handle(204, &url(MISSING), &[*header], "");
        load_frame(&mut state, MISSING);
        assert_eq!(observed(&state), error_document(), "{header:?}");
    }
}

/// A frame in its own thread keeps its document and reports nothing.
#[test]
fn a_frame_thread_keeps_its_document_for_an_answer_without_one() {
    let target = url("https://child.example/next");
    for status in NO_DOCUMENT {
        let network = status_handle(status, &target, &[], "");
        let (mut state, _browser) =
            build_test_content_state_with_url("<p>old</p>", url("https://child.example/"));
        let frame = &mut state.pipeline;
        let generation = frame.generation;
        let (parent, child) = crate::ipc::channel_pair();

        let replaced = iframe::thread::handle_navigate(
            frame,
            &target,
            crate::DocumentActivation::new(true),
            &child,
            &capture_routes().0,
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

        assert_eq!(sent_requests(&network), [format!("GET {target}")]);
        assert!(!replaced, "{status}");
        assert_eq!(frame.generation, generation, "{status}");
        assert_eq!(frame.url, Some(url("https://child.example/")), "{status}");
        assert!(!frame.is_destroyed(), "{status}");
        assert!(parent.try_recv().is_err(), "{status}");
    }
}

#[test]
fn only_the_last_adjacent_navigation_fetches_and_a_204_keeps_the_document() {
    for buffered in [false, true] {
        let (mut state, browser) = build_test_content_state_with_url("<p>current</p>", base());
        let generation = state.pipeline.generation;
        let network = status_handle(204, &url(LAST), &[], "");
        state.pipeline.network_handle = Rc::clone(&network);
        let first = BrowserToContent::Navigate(url(FIRST));
        if buffered {
            state.deferred_reentrant_messages.push_back(first);
        } else {
            browser.send(first).unwrap();
        }
        browser.send(BrowserToContent::Navigate(url(LAST))).unwrap();
        assert!(
            super::event_loop::pump_turn(&mut state, &mut std::time::Instant::now()).is_continue()
        );
        assert_eq!(sent_requests(&network), [format!("GET {LAST}")]);
        assert_eq!(state.pipeline.generation, generation);
        assert!(state.deferred_reentrant_messages.is_empty());
    }
}

#[test]
fn an_intervening_message_preserves_both_navigations() {
    for barrier in [
        BrowserToContent::Navigate(base().join("#part").unwrap()),
        BrowserToContent::Navigate(url("mailto:reader@example.com")),
        BrowserToContent::GoBack,
        BrowserToContent::GoForward,
        BrowserToContent::Reload,
        BrowserToContent::CursorLeft,
    ] {
        let (mut state, browser) = build_test_content_state_with_url("<p>current</p>", base());
        let network = status_handle(204, &url(FIRST), &[], "");
        state.pipeline.network_handle = Rc::clone(&network);
        for message in [
            BrowserToContent::Navigate(url(FIRST)),
            barrier,
            BrowserToContent::Navigate(url(LAST)),
        ] {
            browser.send(message).unwrap();
        }
        assert!(
            super::event_loop::pump_turn(&mut state, &mut std::time::Instant::now()).is_continue()
        );
        assert_eq!(sent_requests(&network), [format!("GET {FIRST}")]);
        assert!(state.looked_ahead.is_some());
        assert_eq!(state.channel.len(), 1);
        for _ in 0..2 {
            assert!(
                super::event_loop::pump_turn(&mut state, &mut std::time::Instant::now())
                    .is_continue()
            );
        }
        let requests = sent_requests(&network);
        let last = format!("GET {LAST}");
        assert_eq!(
            requests.iter().filter(|request| *request == &last).count(),
            1
        );
    }
}
