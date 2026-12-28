//! The prompt of `beforeunload` (HTML §7.4.2.4 *steps to fire beforeunload* step 6), as the
//! content thread asks for it. The cells are those of
//! `docs/plans/2026-12-beforeunload-prompt.md` §10; those with frames are in
//! `content/iframe/unload_prompt_tests.rs`.

use std::convert::Infallible;
use std::rc::Rc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crossbeam_channel::{RecvTimeoutError, Sender, TryRecvError};
use elidex_dom_api::focus::current_focus;
use elidex_ecs::ElementState;
use elidex_form::FormControlState;
use elidex_plugin::{parse_sandboxing_directive, CssColor, LayoutBox, Point, Vector};
use elidex_render::{DisplayList, PictureUpdate};
use elidex_script_session::HostDriver;

use super::error_document_tests::{
    click, entries, in_the_middle, EntryPoint, FIRST, LAST, MISSING,
};
use super::iframe::IframeHandle;
use super::picture_tests::{list_offset, paints};
use super::test_support::{
    base, build_test_content_state_with_url, entity, eval, iframe_entity, send, settle, url,
    user_key, Browser,
};
use super::{event_loop, scroll, ContentState, DEFAULT_POLL_INTERVAL, FRAME_INTERVAL};
use crate::ipc::{BrowserToContent, ContentToBrowser, UnloadAnswer, UnloadPurpose};
use crate::net_test_support::sent_requests;
use crate::screen::check::LAYOUT_RUNS;

use UnloadAnswer::{Leave, Stay};
use UnloadPurpose::{Close, Navigation};

pub(super) const CANCEL: &str = "window.addEventListener('beforeunload', e => e.preventDefault());";

/// What the browser's end got from the content thread.
#[derive(Debug)]
pub(super) enum Got {
    Prompt(UnloadPurpose),
    Message(Box<ContentToBrowser>),
}

/// The browser's end of the channel in a thread of its own, which answers the prompts.
pub(super) struct Answering {
    /// Dropped to end the thread.
    stop: Sender<Infallible>,
    thread: JoinHandle<(Browser, Vec<Got>)>,
}

impl Answering {
    /// The channel's end, and all that it got. The content side must have returned.
    pub(super) fn finish(self) -> (Browser, Vec<Got>) {
        drop(self.stop);
        self.thread.join().unwrap()
    }

    /// The purposes of the prompts.
    pub(super) fn prompts(self) -> Vec<UnloadPurpose> {
        prompts(&self.finish().1)
    }
}

pub(super) fn prompts(got: &[Got]) -> Vec<UnloadPurpose> {
    got.iter()
        .filter_map(|got| match got {
            Got::Prompt(purpose) => Some(*purpose),
            Got::Message(_) => None,
        })
        .collect()
}

/// The pictures sent before the only prompt, and those after it.
#[track_caller]
pub(super) fn pictures(got: &[Got]) -> [Vec<&PictureUpdate>; 2] {
    let at = got.iter().position(|got| matches!(got, Got::Prompt(_)));
    let (before, after) = got.split_at(at.expect("a prompt"));
    assert_eq!(prompts(after).len(), 1);
    [before, after].map(|part| {
        part.iter()
            .filter_map(|got| match got {
                Got::Message(message) => Some(&**message),
                Got::Prompt(_) => None,
            })
            .filter_map(|message| match message {
                ContentToBrowser::Picture(update) => Some(update),
                _ => None,
            })
            .collect()
    })
}

/// Answer the prompts of a content thread with `answers`, in order. A further prompt is
/// recorded and gets no answer. When a request to the service worker comes, `during_wait`
/// arrives first, and then the answer that the request goes to the network.
pub(super) fn answering(
    browser: Browser,
    during_wait: impl IntoIterator<Item = BrowserToContent>,
    answers: impl IntoIterator<Item = UnloadAnswer>,
) -> Answering {
    answering_with(browser, during_wait, answers, || {})
}

/// [`answering`] that calls `on_prompt` at each prompt, before the answer.
pub(super) fn answering_with(
    browser: Browser,
    during_wait: impl IntoIterator<Item = BrowserToContent>,
    answers: impl IntoIterator<Item = UnloadAnswer>,
    mut on_prompt: impl FnMut() + Send + 'static,
) -> Answering {
    let mut during_wait: Vec<_> = during_wait.into_iter().collect();
    let mut answers = answers.into_iter().collect::<Vec<_>>().into_iter();
    let (stop, stopped) = crossbeam_channel::bounded(0);
    let thread = std::thread::spawn(move || {
        let mut got = Vec::new();
        loop {
            // Read before the receive: what the content side sent before the stop is there.
            let last = stopped.try_recv() == Err(TryRecvError::Disconnected);
            let message = match browser.recv_timeout(Duration::from_millis(u64::from(!last))) {
                Ok(message) => message,
                Err(RecvTimeoutError::Timeout) if !last => continue,
                Err(_) => break,
            };
            match message {
                ContentToBrowser::UnloadPrompt { purpose, answer } => {
                    got.push(Got::Prompt(purpose));
                    on_prompt();
                    if let Some(next) = answers.next() {
                        answer.send(next).unwrap();
                    }
                    continue;
                }
                ContentToBrowser::SwFetchRequest { fetch_id, .. } => {
                    let response = BrowserToContent::SwFetchResponse {
                        fetch_id,
                        response: None,
                    };
                    for message in during_wait.drain(..).chain([response]) {
                        browser.send(message).unwrap();
                    }
                }
                _ => {}
            }
            got.push(Got::Message(message.into()));
        }
        (browser, got)
    });
    Answering { stop, thread }
}

/// Something to touch, and something to click for each way that a click navigates.
const CONTROLS: &str = r#"<div id="t" style="height: 20px"></div>
    <a id="link" style="display: block" href="/x">next</a>
    <a id="mail" style="display: block" href="mailto:someone@example.com">mail</a>
    <a id="pop" style="display: block" href="/pop" target="_blank">pop-up</a>
    <form action="/x"><button id="get" name="b" value="v">get</button></form>
    <form action="/x" method="post"><button id="post">post</button></form>"#;

/// Logs both events in the storage of its origin.
const LOGGING: &str = "for (const type of ['beforeunload', 'unload'])
    window.addEventListener(type, () =>
        localStorage.setItem('log', (localStorage.getItem('log') || '') + type + ';'));";

fn touch(state: &mut ContentState) {
    click(state, "t");
}

/// A page in the middle of three entries that has run `script` and that the user has not
/// touched. It logs its events, and its network records the requests and answers none.
fn untouched(script: &str) -> (ContentState, Browser) {
    let (mut state, browser) = in_the_middle(CONTROLS);
    eval(&mut state.pipeline, LOGGING);
    eval(&mut state.pipeline, "globalThis.kept = 'kept';");
    eval(&mut state.pipeline, script);
    (state, browser)
}

/// The same page, touched.
fn touched(script: &str) -> (ContentState, Browser) {
    let (mut state, browser) = untouched(script);
    touch(&mut state);
    (state, browser)
}

fn log(state: &ContentState) -> String {
    let origin = base().origin().ascii_serialization();
    let log = state.web_storage.local_get(&origin, "log");
    log.unwrap_or_default()
}

fn turn(state: &mut ContentState) {
    assert!(event_loop::pump_turn(state, &mut Instant::now()).is_continue());
}

/// Navigate by the address bar, and count the prompts, each answered with Leave.
fn prompts_of_a_navigation((mut state, browser): (ContentState, Browser)) -> usize {
    let answering = answering(browser, [], [Leave, Leave]);
    send(&mut state, BrowserToContent::Navigate(url(MISSING)));
    assert!(state.pipeline.is_error_document(), "the navigation commits");
    assert_eq!(log(&state), "beforeunload;unload;");
    answering.prompts().len()
}

/// C7: what the listeners do, on a page that the user touched.
#[test]
fn a_canceled_event_or_a_return_value_wants_a_prompt() {
    for (script, expected) in [
        (CANCEL, 1),
        (
            "window.addEventListener('beforeunload', e => { e.returnValue = 'x'; });",
            1,
        ),
        ("window.onbeforeunload = () => 'x';", 1),
        ("window.addEventListener('beforeunload', () => {});", 0),
        (
            "window.addEventListener('beforeunload', e => { e.returnValue = ''; });",
            0,
        ),
    ] {
        assert_eq!(
            prompts_of_a_navigation(touched(script)),
            expected,
            "{script}"
        );
    }
}

/// C7b and the rest of the table of C7: the user activated the Window at some time, and the
/// sandbox allows modals. C7b with a frame is beside the other cells with frames.
#[test]
fn a_prompt_needs_an_activation_and_a_sandbox_that_allows_modals() {
    assert_eq!(prompts_of_a_navigation(untouched(CANCEL)), 0);
    for (directive, expected) in [
        ("allow-scripts allow-same-origin", 0),
        ("allow-scripts allow-same-origin allow-modals", 1),
    ] {
        let mut page = touched(CANCEL);
        let flags = parse_sandboxing_directive(directive);
        page.0.pipeline.runtime.set_sandbox_flags(flags);
        assert_eq!(prompts_of_a_navigation(page), expected, "{directive}");
    }
}

/// C7c: a pop-up consumes the transient activation, and the sticky one stays.
#[test]
fn a_consumed_activation_still_allows_the_prompt() {
    let (mut state, browser) = untouched(CANCEL);
    click(&mut state, "pop");
    assert!(!state.pipeline.has_transient_activation());
    assert_eq!(prompts_of_a_navigation((state, browser)), 1);
}

#[test]
fn a_destroyed_document_wants_no_prompt() {
    let (mut state, _browser) = touched(CANCEL);
    state.pipeline.destroy();
    assert!(!state.pipeline.fire_beforeunload());
}

fn run(state: &mut ContentState, script: &str) {
    eval(&mut state.pipeline, script);
    settle(state);
}

/// Each way to navigate the page.
const WAYS: [EntryPoint; 11] = [
    ("address bar", |s| {
        send(s, BrowserToContent::Navigate(url(MISSING)));
    }),
    ("link", |s| click(s, "link")),
    ("form get", |s| click(s, "get")),
    ("form post", |s| click(s, "post")),
    ("location.href", |s| run(s, "location.href = '/x'")),
    ("replace", |s| run(s, "location.replace('/x')")),
    ("location.reload", |s| run(s, "location.reload()")),
    ("history.back", |s| run(s, "history.back()")),
    ("reload message", |s| send(s, BrowserToContent::Reload)),
    ("back message", |s| send(s, BrowserToContent::GoBack)),
    ("forward message", |s| send(s, BrowserToContent::GoForward)),
];

/// C8: a refusal changes nothing, and the next navigation asks again.
#[test]
fn a_refused_navigation_leaves_everything() {
    for (name, start) in WAYS {
        let (mut state, browser) = touched(CANCEL);
        let network = Rc::clone(&state.pipeline.network_handle);
        let answering = answering(browser, [], [Stay, Stay]);

        for asked in 1..=2 {
            start(&mut state);
            settle(&mut state);

            assert!(sent_requests(&network).is_empty(), "{name}");
            let kept = state.pipeline.runtime.eval_string("globalThis.kept");
            assert_eq!(kept, "kept", "{name}");
            assert_eq!(state.pipeline.url, Some(base()), "{name}");
            assert_eq!(entries(&state), [FIRST, base().as_str(), LAST], "{name}");
            assert_eq!(state.nav_controller.current_index(), 1, "{name}");
            assert_eq!(log(&state), "beforeunload;".repeat(asked), "{name}");
        }
        let (_browser, got) = answering.finish();
        assert_eq!(prompts(&got), [Navigation, Navigation], "{name}");
        let told = got.iter().any(|got| match got {
            Got::Prompt(_) => false,
            Got::Message(message) => matches!(
                **message,
                ContentToBrowser::UrlChanged { .. } | ContentToBrowser::NavigationFailed { .. }
            ),
        });
        assert!(!told, "{name}: {got:?}");
    }
}

/// C8b
#[test]
fn a_confirmed_navigation_goes_on() {
    for (name, start) in WAYS {
        let (mut state, browser) = touched(CANCEL);
        let network = Rc::clone(&state.pipeline.network_handle);
        let answering = answering(browser, [], [Leave]);

        start(&mut state);
        settle(&mut state);

        assert_eq!(sent_requests(&network).len(), 1, "{name}");
        assert!(state.pipeline.is_error_document(), "{name}");
        assert_eq!(log(&state), "beforeunload;unload;", "{name}");
        assert_eq!(answering.prompts(), [Navigation], "{name}");
    }
}

/// A refused traversal has not moved the cursor, so the `pushState` behind it in the queue
/// applies, as behind a traversal without a document.
#[test]
fn a_push_state_behind_a_refused_traversal_applies() {
    let (mut state, browser) = touched(CANCEL);
    let answering = answering(browser, [], [Stay]);

    run(
        &mut state,
        "history.back(); history.pushState(null, '', '/pushed');",
    );

    let pushed = "https://example.com/pushed";
    assert_eq!(entries(&state), [FIRST, base().as_str(), pushed]);
    assert_eq!(answering.prompts(), [Navigation]);
}

/// C8c: *pause* (HTML §8.1.7.3) step 3 comes before the prompt.
#[test]
fn the_page_is_painted_before_the_prompt() {
    let (mut state, browser) = touched(
        "window.addEventListener('beforeunload', e => {
             e.preventDefault();
             document.body.setAttribute('style', 'background: lime');
         });",
    );
    let answering = answering(browser, [], [Stay]);

    send(&mut state, BrowserToContent::Reload);

    let (_browser, got) = answering.finish();
    let [before, _] = pictures(&got);
    let page = before.last().and_then(|update| update.page.as_ref());
    let lime = CssColor::rgb(0, 255, 0);
    assert!(paints(page.expect("a list of the page"), lime));
}

/// C8d
#[test]
fn the_painted_page_is_at_the_offset_of_the_wheel() {
    let (mut state, browser) = touched(CANCEL);
    eval(
        &mut state.pipeline,
        "document.getElementById('t').setAttribute('style', 'height: 3000px');",
    );
    turn(&mut state);
    scroll::handle_wheel(&mut state, Vector::new(0., 100.), Point::new(5., 5.));
    super::test_support::drain_browser(&browser);
    let answering = answering(browser, [], [Stay]);

    send(&mut state, BrowserToContent::Reload);
    turn(&mut state);

    let (_browser, got) = answering.finish();
    for updates in pictures(&got) {
        let lists: Vec<&DisplayList> = updates.iter().filter_map(|u| u.page.as_deref()).collect();
        assert!(!lists.is_empty());
        for list in lists {
            assert_eq!(list_offset(list), Some(100.));
        }
    }
}

/// C8e: only a render in full takes the focus away from the frame.
#[test]
fn the_turn_after_a_refusal_sees_a_focus_that_the_listener_moved() {
    let (mut state, browser) = build_test_content_state_with_url(
        "<input id=i><iframe id=f srcdoc='<input id=c style=\"display: block; height: 140px\">'></iframe>",
        base(),
    );
    state.nav_controller.push(base());
    eval(
        &mut state.pipeline,
        "window.addEventListener('beforeunload', e => {
             e.preventDefault();
             document.getElementById('i').focus();
         });",
    );
    // The middle of the frame is in its field.
    click(&mut state, "f");
    assert!(state.pipeline.has_sticky_activation());
    let frame = iframe_entity(&state);
    let IframeHandle::InProcess(ip) = &mut state.iframes.get_mut(frame).unwrap().handle else {
        panic!("expected an in-process frame");
    };
    let field = super::test_support::by_id(&ip.pipeline, "c");
    super::focus::set_focus(&mut ip.pipeline, field);
    turn(&mut state);
    assert_eq!(state.focused_iframe, Some(frame));
    let answering = answering(browser, [], [Stay]);

    send(&mut state, BrowserToContent::Reload);
    assert_eq!(state.focused_iframe, Some(frame), "the prompt only paints");
    turn(&mut state);

    assert_eq!(state.focused_iframe, None);
    let IframeHandle::InProcess(ip) = &state.iframes.get(frame).unwrap().handle else {
        panic!("expected an in-process frame");
    };
    assert_eq!(current_focus(&ip.pipeline.dom, ip.pipeline.document), None);
    user_key(&mut state, "a");
    let typed = {
        let world = state.pipeline.dom.world();
        let field = world.get::<&FormControlState>(entity(&state, "i"));
        field.unwrap().value().to_string()
    };
    assert_eq!(typed, "a");
    assert_eq!(answering.prompts(), [Navigation]);
}

/// C8g
#[test]
fn a_prompt_that_changes_nothing_lays_nothing_out() {
    let (mut state, browser) = touched(CANCEL);
    turn(&mut state);
    let answering = answering(browser, [], [Stay]);
    let layouts = LAYOUT_RUNS.get();

    send(&mut state, BrowserToContent::Reload);
    assert_eq!(LAYOUT_RUNS.get(), layouts);
    turn(&mut state);

    assert_eq!(LAYOUT_RUNS.get(), layouts);
    assert_eq!(answering.prompts(), [Navigation]);
}

/// The render that a prompt left does not wait for the poll interval, but a hidden page has
/// no frames to wait for.
#[test]
fn an_owed_render_ends_the_wait_at_the_next_frame() {
    let (mut state, _browser) = build_test_content_state_with_url("", base());
    let wait = |state: &mut ContentState| {
        let now = Instant::now();
        event_loop::idle_wait_timeout(state, now, now)
    };
    assert_eq!(wait(&mut state), DEFAULT_POLL_INTERVAL);
    state.pipeline.update_due = true;
    assert_eq!(wait(&mut state), FRAME_INTERVAL);
    state.system_visible = false;
    assert_eq!(wait(&mut state), DEFAULT_POLL_INTERVAL);
}

/// A page that asks and whose requests go through a service worker first.
fn controlled() -> (ContentState, Browser) {
    let (mut state, browser) = touched(CANCEL);
    state.pipeline.runtime.seed_sw_client(Some(base()), &[]);
    (state, browser)
}

/// C9: *navigate* (HTML §7.4.2.2) sets the ongoing navigation in step 21, before the check.
#[test]
fn a_refused_navigation_ends_the_one_that_waits() {
    let (mut state, browser) = controlled();
    let network = Rc::clone(&state.pipeline.network_handle);
    let second = BrowserToContent::Navigate(url(MISSING));
    let answering = answering(browser, [second], [Leave, Stay]);

    send(&mut state, BrowserToContent::Reload);

    assert!(sent_requests(&network).is_empty());
    assert_eq!(log(&state), "beforeunload;beforeunload;");
    assert_eq!(answering.prompts(), [Navigation, Navigation]);
}

/// C10: *apply the history step* (HTML §7.4.6.1) sets it in step 8.4, after the check.
#[test]
fn a_refused_reload_leaves_the_navigation_that_waits() {
    let (mut state, browser) = controlled();
    let network = Rc::clone(&state.pipeline.network_handle);
    let answering = answering(browser, [BrowserToContent::Reload], [Leave, Stay]);

    send(&mut state, BrowserToContent::Navigate(url(MISSING)));

    assert_eq!(sent_requests(&network), [format!("GET {MISSING}")]);
    assert_eq!(entries(&state), [FIRST, base().as_str(), MISSING]);
    assert_eq!(answering.prompts(), [Navigation, Navigation]);
}

/// C19: a close that is refused during the wait. In a traversal the reentrancy guard buffers
/// the other messages, but not this one.
#[test]
fn a_refused_close_leaves_the_navigation_that_waits() {
    let ways: [EntryPoint; 2] = [
        ("address bar", |s| {
            send(s, BrowserToContent::Navigate(url(MISSING)));
        }),
        ("history.back", |s| run(s, "history.back()")),
    ];
    for (name, start) in ways {
        let (mut state, browser) = controlled();
        let network = Rc::clone(&state.pipeline.network_handle);
        let answering = answering(browser, [BrowserToContent::Close], [Leave, Stay]);

        start(&mut state);

        assert_eq!(sent_requests(&network).len(), 1, "{name}");
        assert!(state.pipeline.is_error_document(), "{name}");
        assert_eq!(log(&state), "beforeunload;beforeunload;unload;", "{name}");
        assert_eq!(answering.prompts(), [Navigation, Close], "{name}");
    }
}

/// C14: a refused close leaves the page and its loop; the next one is a new request.
#[test]
fn a_refused_close_changes_nothing_and_the_next_one_asks_again() {
    let (mut state, browser) = touched(CANCEL);
    eval(
        &mut state.pipeline,
        "setTimeout(() => localStorage.setItem('ran', 'yes'), 0);",
    );
    std::thread::sleep(Duration::from_millis(5));
    for _ in 0..2 {
        browser.send(BrowserToContent::Close).unwrap();
    }
    let answering = answering(browser, [], [Stay, Leave]);

    turn(&mut state);
    let origin = base().origin().ascii_serialization();
    let ran = state.web_storage.local_get(&origin, "ran");
    assert_eq!(ran.as_deref(), Some("yes"));
    assert_eq!(log(&state), "beforeunload;");

    assert!(event_loop::pump_turn(&mut state, &mut Instant::now()).is_break());
    assert_eq!(log(&state), "beforeunload;beforeunload;unload;");
    assert_eq!(answering.prompts(), [Close, Close]);
}

/// C15: the forced end fires the event and asks nobody.
#[test]
fn a_shutdown_shows_no_prompt() {
    let (mut state, browser) = touched(CANCEL);
    browser.send(BrowserToContent::Shutdown).unwrap();
    let answering = answering(browser, [], [Stay]);

    assert!(event_loop::pump_turn(&mut state, &mut Instant::now()).is_break());

    assert_eq!(log(&state), "beforeunload;unload;");
    assert_eq!(answering.prompts(), []);
}

/// C16: the browser's end goes away while the prompt is open, and before it is sent.
#[test]
fn a_prompt_that_nobody_can_answer_goes_on() {
    for open in [true, false] {
        let (mut state, browser) = touched(CANCEL);
        let gone = std::thread::spawn(move || {
            let is_prompt = |message| matches!(message, ContentToBrowser::UnloadPrompt { .. });
            let limit = Duration::from_secs(20);
            while open && !is_prompt(browser.recv_timeout(limit).unwrap()) {}
        });
        if !open {
            gone.join().unwrap();
        }

        send(&mut state, BrowserToContent::Reload);

        assert!(state.pipeline.is_error_document(), "open: {open}");
        assert!(event_loop::pump_turn(&mut state, &mut Instant::now()).is_break());
    }
}

/// C18b: a close is taken before the messages that the reentrancy guard buffered, and
/// before those that came earlier in the channel.
#[test]
fn a_close_goes_before_the_messages_that_wait() {
    let (mut state, browser) = build_test_content_state_with_url("", base());
    state
        .deferred_reentrant_messages
        .push_back(BrowserToContent::CursorLeft);
    let pointer = BrowserToContent::MouseMove {
        point: Point::new(1., 1.),
        client_point: Point::new(1., 1.),
        placement_seq: 0,
    };
    for message in [pointer, BrowserToContent::Close] {
        browser.send(message).unwrap();
    }

    assert!(event_loop::pump_turn(&mut state, &mut Instant::now()).is_break());

    assert!(state.pipeline.is_destroyed());
    assert_eq!(state.deferred_reentrant_messages.len(), 2);
}

/// C20: the page stays whatever the user would say.
#[test]
fn a_url_without_a_document_shows_no_prompt() {
    let (mut state, browser) = touched(CANCEL);
    let answering = answering(browser, [], [Stay]);

    click(&mut state, "mail");
    settle(&mut state);

    assert_eq!(log(&state), "beforeunload;");
    assert_eq!(answering.prompts(), []);
}

/// C24: the string of a listener stays in the content thread.
#[test]
fn no_message_has_the_text_of_the_page() {
    let (mut state, browser) =
        touched("window.addEventListener('beforeunload', e => { e.returnValue = 'secret'; });");
    let answering = answering(browser, [], [Stay]);

    send(&mut state, BrowserToContent::Reload);
    turn(&mut state);

    let (_browser, got) = answering.finish();
    assert_eq!(prompts(&got), [Navigation]);
    assert!(!format!("{got:?}").contains("secret"));
}

/// C25c: a press opens the prompt, and its release comes while the prompt is open.
#[test]
fn the_release_after_a_refusal_ends_the_active_state() {
    let (mut state, browser) = touched(CANCEL);
    let is_active = |state: &ContentState| {
        let world = state.pipeline.dom.world();
        let link = world.get::<&ElementState>(entity(state, "link"));
        link.is_ok_and(|link| link.contains(ElementState::ACTIVE))
    };
    // A press makes the elements under the pointer active.
    let link = entity(&state, "link");
    let middle = {
        let world = state.pipeline.dom.world();
        let link = world.get::<&LayoutBox>(link).unwrap();
        link.border_box().center()
    };
    super::event_handlers::handle_mouse_move(&mut state, middle);
    browser
        .send(BrowserToContent::MouseRelease { button: 0 })
        .unwrap();
    let answering = answering(browser, [], [Stay]);

    click(&mut state, "link");
    assert!(is_active(&state));
    turn(&mut state);

    assert!(!is_active(&state));
    assert_eq!(answering.prompts(), [Navigation]);
}

fn key_down(key: &str) -> BrowserToContent {
    BrowserToContent::KeyDown {
        key: key.into(),
        code: String::new(),
        repeat: false,
        mods: crate::ipc::ModifierState::default(),
    }
}

#[test]
fn the_service_worker_wait_dispatches_keys_in_arrival_order() {
    let (mut state, browser) = untouched(
        "window.addEventListener('keydown', e => localStorage.setItem('keys', (localStorage.getItem('keys') || '') + e.key));",
    );
    state.pipeline.runtime.seed_sw_client(Some(base()), &[]);
    state.pipeline.network_handle =
        crate::net_test_support::status_handle(204, &url(MISSING), &[], "");
    browser
        .send(BrowserToContent::Navigate(url(MISSING)))
        .unwrap();
    browser.send(key_down("1")).unwrap();
    let answers = answering(browser, [key_down("2")], []);

    turn(&mut state);

    assert_eq!(
        state
            .web_storage
            .local_get(&base().origin().ascii_serialization(), "keys")
            .as_deref(),
        Some("12")
    );
    assert!(answers.prompts().is_empty());
}

#[test]
fn a_key_before_close_can_make_the_page_ask_to_stay() {
    let (mut state, browser) = untouched(
        "window.addEventListener('keydown', () => window.addEventListener('beforeunload', e => e.preventDefault()));",
    );
    browser.send(key_down("x")).unwrap();
    browser.send(BrowserToContent::Close).unwrap();
    let answers = answering(browser, [], [Stay]);

    turn(&mut state);
    assert!(log(&state).is_empty());
    turn(&mut state);
    assert_eq!(answers.prompts(), [Close]);
    assert_eq!(log(&state), "beforeunload;");
}

#[test]
fn a_close_following_a_navigation_is_next_after_the_response() {
    let (mut state, browser) = touched(CANCEL);
    let network = crate::net_test_support::status_handle(204, &url(MISSING), &[], "");
    state.pipeline.network_handle = Rc::clone(&network);
    browser
        .send(BrowserToContent::Navigate(url(MISSING)))
        .unwrap();
    browser.send(BrowserToContent::Close).unwrap();
    let answers = answering(browser, [], [Leave, Stay]);

    turn(&mut state);
    assert_eq!(sent_requests(&network), [format!("GET {MISSING}")]);
    turn(&mut state);
    assert_eq!(answers.prompts(), [Navigation, Close]);
}

#[test]
fn a_close_after_navigation_can_end_the_service_worker_wait() {
    let (mut state, browser) = controlled();
    let source = Rc::clone(&state.pipeline.network_handle);
    browser
        .send(BrowserToContent::Navigate(url(MISSING)))
        .unwrap();
    browser.send(BrowserToContent::Close).unwrap();
    let answers = answering(browser, [], [Leave, Leave]);

    assert!(event_loop::pump_turn(&mut state, &mut Instant::now()).is_break());
    assert!(sent_requests(&source).is_empty());
    assert_eq!(answers.prompts(), [Navigation, Close]);
}

#[test]
fn a_key_after_a_204_can_make_the_page_ask_to_stay() {
    let (mut state, browser) = untouched(
        "window.addEventListener('keydown', () => window.addEventListener('beforeunload', e => e.preventDefault()));",
    );
    state.pipeline.network_handle =
        crate::net_test_support::status_handle(204, &url(MISSING), &[], "");
    browser
        .send(BrowserToContent::Navigate(url(MISSING)))
        .unwrap();
    browser.send(key_down("x")).unwrap();
    browser.send(BrowserToContent::Close).unwrap();
    let answers = answering(browser, [], [Stay]);
    turn(&mut state);
    turn(&mut state);
    turn(&mut state);
    assert_eq!(answers.prompts(), [Close]);
}
