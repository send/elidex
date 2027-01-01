//! User activation over the Windows of a tree (HTML §6.4): who writes it, and who
//! consumes it.

use std::rc::Rc;
use std::time::{Duration, Instant};

use elidex_navigation::DrainCoordinator;
use elidex_net::broker::NetworkHandle;
use elidex_plugin::{parse_sandboxing_directive, LayoutBox};
use elidex_script_session::{take_script_request, HostDriver, NavigationType};

use super::document_network_tests::text_response;
use super::event_handlers::{handle_click, handle_key};
use super::focus::set_focus;
use super::iframe::{self, BrowserToIframe, IframeHandle, IframeToBrowser};
use super::link_nav::link_source_has_activation;
use super::test_support::{
    base, build_test_content_state_with_url, capture_routes, entity, eval, event_log,
    log_listener_js, send, serve_page, synth_loaded, Browser,
};
use super::ContentState;
use crate::ipc::{
    BrowserToContent, ContentToBrowser, LocalChannel, ModifierState, MouseClickEvent,
};
use crate::PipelineResult;

/// The document of a frame: a button over the whole default frame box.
macro_rules! button_page {
    () => {
        "<body style='margin:0'>\
         <button id='b' style='display:block;width:300px;height:150px'>b</button>"
    };
}

/// A frame with the top document's origin and one with an opaque origin.
const FRAMES: &str = concat!(
    "<iframe id=\"plain\" name=\"child\" srcdoc=\"",
    button_page!(),
    "\"></iframe><iframe id=\"boxed\" sandbox srcdoc=\"",
    button_page!(),
    "\"></iframe>"
);

/// A block link `#l` to `/y` in the top document.
const LINK_TO_TOP: &str = "<a id=\"l\" href=\"/y\" target=\"_top\" \
    style=\"display:block;width:100px;height:50px\"></a>";

fn setup(body: &str) -> (ContentState, Browser) {
    build_test_content_state_with_url(&format!("<!DOCTYPE html><body>{body}</body>"), base())
}

/// [`FRAMES`] and a block `#d`.
fn setup_frames() -> (ContentState, Browser) {
    setup(&format!(
        "{FRAMES}<div id=\"d\" style=\"width:100px;height:50px\"></div>"
    ))
}

fn frame<'a>(state: &'a mut ContentState, id: &str) -> &'a mut PipelineResult {
    let element = entity(state, id);
    match &mut state.iframes.get_mut(element).unwrap().handle {
        IframeHandle::InProcess(frame) => &mut frame.pipeline,
        IframeHandle::OutOfProcess(_) => panic!("#{id} is in-process"),
    }
}

/// Whether the top Window, that of `#plain` and that of `#boxed` are active.
fn active(state: &mut ContentState) -> [bool; 3] {
    [
        state.pipeline.has_transient_activation(),
        frame(state, "plain").has_transient_activation(),
        frame(state, "boxed").has_transient_activation(),
    ]
}

fn activate_all(state: &mut ContentState) {
    state.pipeline.notify_user_activation();
    frame(state, "plain").notify_user_activation();
    frame(state, "boxed").notify_user_activation();
    assert_eq!(active(state), [true; 3]);
}

/// Put the frame `#id` behind a channel whose other end the test holds.
pub(super) fn move_to_thread(
    state: &mut ContentState,
    id: &str,
) -> LocalChannel<IframeToBrowser, BrowserToIframe> {
    let (parent, child) = crate::ipc::channel_pair::<BrowserToIframe, IframeToBrowser>();
    let element = entity(state, id);
    state.iframes.get_mut(element).unwrap().handle =
        IframeHandle::OutOfProcess(iframe::OutOfProcessIframe {
            generation: crate::DocumentGeneration::fresh(),
            needs_animation_frame: false,
            frame_requested: None,
            admitted: false,
            sent_viewport: elidex_plugin::Size::ZERO,
            channel: parent,
            thread: None,
        });
    child
}

fn click_at(point: elidex_plugin::Point) -> MouseClickEvent {
    MouseClickEvent {
        point,
        client_point: point.to_f64(),
        button: 0,
        mods: ModifierState::default(),
        placement_seq: 0,
    }
}

/// A user click in the middle of the box of `#id`.
fn click(state: &mut ContentState, id: &str) {
    let point = state
        .pipeline
        .dom
        .world()
        .get::<&LayoutBox>(entity(state, id))
        .expect("a layout box")
        .border_box()
        .center();
    handle_click(state, &click_at(point));
}

fn opened_tabs(browser: &Browser) -> Vec<String> {
    std::iter::from_fn(|| browser.try_recv().ok())
        .filter_map(|message| match message {
            ContentToBrowser::OpenNewTab(url) => Some(url.to_string()),
            _ => None,
        })
        .collect()
}

/// W18b 1.
#[test]
fn a_click_in_the_top_document_activates_the_same_origin_frames() {
    let (mut state, _browser) = setup_frames();
    assert_eq!(active(&mut state), [false; 3]);
    click(&mut state, "d");
    assert_eq!(active(&mut state), [true, true, false]);
}

/// W18b 2.
#[test]
fn a_click_in_a_frame_activates_the_frame_and_its_ancestor() {
    for (id, expected) in [
        ("plain", [true, true, false]),
        ("boxed", [true, false, true]),
    ] {
        let (mut state, _browser) = setup_frames();
        click(&mut state, id);
        assert_eq!(active(&mut state), expected, "{id}");
    }
}

/// W18b 3.
#[test]
fn a_click_routed_to_a_frame_thread_activates_on_both_threads() {
    let (mut state, _browser) = setup_frames();
    let child = move_to_thread(&mut state, "boxed");
    click(&mut state, "boxed");
    assert!(state.pipeline.has_transient_activation());
    assert!(!frame(&mut state, "plain").has_transient_activation());
    let Ok(BrowserToIframe::MouseClick(routed)) = child.try_recv() else {
        panic!("the click is sent to the frame thread")
    };

    // What the frame thread does with the message.
    let (mut thread, _browser) = setup("<div id=\"d\" style=\"height:500px\"></div>");
    assert!(!thread.pipeline.has_transient_activation());
    iframe::dispatch_click_in_pipeline(&mut thread.pipeline, &routed);
    assert!(thread.pipeline.has_transient_activation());
}

/// W18b 4.
#[test]
fn a_frames_listener_reads_the_activation_of_its_click() {
    for event_type in ["mousedown", "focus"] {
        let (mut state, _browser) = setup(&format!(
            "<iframe id=\"f\" sandbox=\"allow-scripts \
             allow-top-navigation-by-user-activation\" srcdoc=\"{}<script>\
             document.getElementById('b').addEventListener('{event_type}', \
             () => window.open('https://example.com/x', '_top'))</script>\"></iframe>",
            button_page!()
        ));
        click(&mut state, "f");
        let child = frame(&mut state, "f");
        let navigation = take_script_request(&mut child.dom, child.document)
            .unwrap_or_else(|| panic!("{event_type}: a navigation is requested"));
        assert_eq!(navigation.url, "https://example.com/x", "{event_type}");
        assert_eq!(navigation.nav_type, NavigationType::Push, "{event_type}");
    }
}

/// W18c 1.
#[test]
fn a_keydown_activates_but_for_escape_and_reserved_shortcuts() {
    #[derive(Clone, Copy, Debug)]
    enum Focus {
        Input,
        Nothing,
        Frame,
    }

    let none = ModifierState::default();
    let command = ModifierState {
        ctrl: cfg!(not(target_os = "macos")),
        meta: cfg!(target_os = "macos"),
        ..none
    };
    for (event_type, key, repeat, mods, expected) in [
        ("keydown", "a", false, none, true),
        ("keydown", "Shift", false, none, true),
        ("keydown", "a", true, none, true),
        ("keydown", "Escape", false, none, false),
        ("keyup", "a", false, none, false),
        ("keydown", "5", false, command, false),
    ] {
        for focus in [Focus::Input, Focus::Nothing, Focus::Frame] {
            let (mut state, _browser) = setup(&format!("<input id=\"i\">{FRAMES}"));
            match focus {
                Focus::Input => {
                    let input = entity(&state, "i");
                    set_focus(&mut state.pipeline, input);
                }
                Focus::Nothing => {}
                Focus::Frame => {
                    let element = entity(&state, "plain");
                    set_focus(&mut state.pipeline, element);
                    state.focused_iframe = Some(element);
                }
            }
            handle_key(&mut state, event_type, key, "", repeat, mods);
            assert_eq!(
                active(&mut state),
                [expected, expected, false],
                "{event_type} of {key}, repeat = {repeat}, {mods:?}, focus = {focus:?}"
            );
        }
    }
}

/// The frame thread's part of W18c 1.
#[test]
fn a_keydown_activates_in_a_frame_thread() {
    for (event_type, key, expected) in [
        ("keydown", "a", true),
        ("keydown", "Escape", false),
        ("keyup", "a", false),
    ] {
        let (mut state, _browser) = setup("");
        let mods = ModifierState::default();
        iframe::dispatch_key_in_pipeline(&mut state.pipeline, event_type, key, "", false, mods);
        assert_eq!(
            state.pipeline.has_transient_activation(),
            expected,
            "{event_type} of {key}"
        );
    }
}

/// W18c 3.
#[test]
fn an_event_that_a_script_makes_does_not_activate() {
    let (mut state, _browser) = setup_frames();
    eval(
        &mut state.pipeline,
        concat!(
            log_listener_js!(),
            "const d = document.getElementById('d'); \
             listen(d, 'click'); listen(d, 'mousedown'); \
             setTimeout(() => ['click', 'mousedown'].forEach( \
                 type => d.dispatchEvent(new MouseEvent(type))), 0);"
        ),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while event_log(&state.pipeline) != "click,mousedown" {
        assert!(Instant::now() < deadline, "the timer runs");
        let _ = state.pipeline.pump_host_turn();
    }
    assert_eq!(active(&mut state), [false; 3]);
}

/// W18d, the value that the default action of a link reads.
#[test]
fn a_link_reads_the_activation_that_the_listeners_leave() {
    for (listener, expected) in [
        ("e.preventDefault()", true),
        ("e.preventDefault(); window.open('/x')", false),
    ] {
        let (mut state, _browser) = setup(LINK_TO_TOP);
        eval(
            &mut state.pipeline,
            &format!(
                "document.getElementById('l').addEventListener('click', e => {{ {listener} }})"
            ),
        );
        assert!(!link_source_has_activation(&state));
        click(&mut state, "l");
        assert_eq!(link_source_has_activation(&state), expected, "{listener}");
    }
}

/// W18d, the default action: `window.open` in the listener takes the activation that the
/// navigation of the top needs.
#[test]
fn a_link_to_the_top_needs_the_activation_that_an_open_consumes() {
    let y = url::Url::parse("https://example.com/y").unwrap();
    for (listener, tab, landed) in [
        ("", None, y.clone()),
        ("window.open('/x')", Some("https://example.com/x"), base()),
    ] {
        let (mut state, browser) = setup(LINK_TO_TOP);
        serve_page(&mut state, &y, "<!DOCTYPE html><body></body>");
        state.pipeline.runtime.set_iframe_depth(1);
        state
            .pipeline
            .runtime
            .set_sandbox_flags(parse_sandboxing_directive(
                "allow-scripts allow-popups allow-top-navigation-by-user-activation",
            ));
        eval(
            &mut state.pipeline,
            &format!(
                "document.getElementById('l').addEventListener('click', () => {{ {listener} }})"
            ),
        );
        click(&mut state, "l");
        assert_eq!(
            opened_tabs(&browser),
            tab.into_iter().collect::<Vec<_>>(),
            "{listener}"
        );
        assert_eq!(state.pipeline.url.as_ref(), Some(&landed), "{listener}");
    }
}

/// A script navigation before the end of the load pushes an entry only with the user
/// activation of its window (HTML §7.2.4 *Location-object navigate* step 3). An open of a
/// tab before it consumes the activation of the click, so the navigation replaces.
#[test]
fn a_location_after_an_open_in_a_click_during_load_replaces() {
    let [page, script, y] = ["/page", "/wait.js", "/y"].map(|path| base().join(path).unwrap());
    let html = "<!DOCTYPE html><body><div id=d style='width:100px;height:50px'></div>\
                <script async src='/wait.js'></script>";
    for (listener, tab, added) in [
        ("location.assign('/y')", None, 1),
        (
            "window.open('/x'); location.assign('/y')",
            Some("https://example.com/x"),
            0,
        ),
    ] {
        let (mut state, browser) = setup("");
        state.pipeline.network_handle = Rc::new(NetworkHandle::mock_with_responses(vec![
            (page.clone(), Ok(text_response(&page, html))),
            (script.clone(), Ok(text_response(&script, ""))),
            (y.clone(), Ok(text_response(&y, "<!DOCTYPE html><body>"))),
        ]));
        send(&mut state, BrowserToContent::Navigate(page.clone()));
        // The answer of the async script does not arrive, so the load does not end.
        let doc = &state.pipeline;
        assert_eq!(doc.network_handle.drain_events().len(), 1);
        assert!(!doc.dom.is_completely_loaded(doc.document));
        let length = state.nav_controller.len();
        eval(
            &mut state.pipeline,
            &format!(
                "document.getElementById('d').addEventListener('click', () => {{ {listener} }})"
            ),
        );
        click(&mut state, "d");
        assert_eq!(
            opened_tabs(&browser),
            tab.into_iter().collect::<Vec<_>>(),
            "{listener}"
        );
        assert_eq!(state.pipeline.url.as_ref(), Some(&y), "{listener}");
        assert_eq!(state.nav_controller.len(), length + added, "{listener}");
    }
}

/// W20 b.
#[test]
fn a_routed_open_consumes_the_activation_of_every_window() {
    let (mut state, browser) = setup(&format!("{FRAMES}<iframe id=\"thread\"></iframe>"));
    let child = move_to_thread(&mut state, "thread");
    activate_all(&mut state);
    eval(&mut state.pipeline, "window.open('/x')");
    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
    assert_eq!(opened_tabs(&browser), ["https://example.com/x"]);
    assert_eq!(active(&mut state), [false; 3]);
    assert!(std::iter::from_fn(|| child.try_recv().ok())
        .any(|message| matches!(message, BrowserToIframe::ConsumeUserActivation)));
}

/// W20 c.
#[test]
fn a_frame_thread_consumes_when_it_is_told() {
    const WAIT: Duration = Duration::from_secs(10);

    let url = "https://child.example/page";
    let entry = iframe::make_out_of_process_entry(
        synth_loaded(concat!("<!DOCTYPE html>", button_page!()), url),
        crate::PreEvalFrameState {
            origin: elidex_plugin::SecurityOrigin::from_url(&url::Url::parse(url).unwrap()),
            sandbox_flags: elidex_plugin::SandboxingFlagSet::unsandboxed(),
            iframe_depth: 1,
            credentialless: false,
            referrer: None,
            about_base_url: None,
            csp_list: None,
            top_level_creation_url: None,
            srcdoc_referrer_source: None,
        },
        crate::ipc::DeviceFacts::default(),
        std::sync::Arc::default(),
        elidex_plugin::SecurityOrigin::from_url(&base()),
    );
    let IframeHandle::OutOfProcess(mut oop) = entry.handle else {
        panic!("the frame has a thread")
    };
    let is_active = |channel: &LocalChannel<BrowserToIframe, IframeToBrowser>| {
        let (answer, answered) = crossbeam_channel::bounded(1);
        channel
            .send(BrowserToIframe::TestTransientActivation(answer))
            .unwrap();
        answered.recv_timeout(WAIT).expect("the loop answers")
    };

    oop.channel
        .send(BrowserToIframe::Activate {
            visible: true,
            routes: capture_routes().0,
        })
        .unwrap();
    // The first frame has the layout that the hit test reads.
    while !matches!(
        oop.channel.recv_timeout(WAIT).expect("the first frame"),
        IframeToBrowser::Picture(_)
    ) {}
    assert!(!is_active(&oop.channel));
    let click = click_at(elidex_plugin::Point::new(50.0, 50.0));
    oop.channel
        .send(BrowserToIframe::MouseClick(click))
        .unwrap();
    assert!(is_active(&oop.channel));
    oop.channel
        .send(BrowserToIframe::ConsumeUserActivation)
        .unwrap();
    assert!(!is_active(&oop.channel));

    oop.channel.send(BrowserToIframe::Shutdown).unwrap();
    oop.thread.take().unwrap().join().unwrap();
}

/// W20 d, `window.open`.
#[test]
fn an_open_consumes_when_it_makes_a_new_tab() {
    for (script, flags, tab, consumed) in [
        (
            "window.open('/x', 'nobody')",
            None,
            Some("https://example.com/x"),
            true,
        ),
        ("window.open('/x', 'child')", None, None, false),
        (
            "window.open('/x', 'nobody')",
            Some("allow-scripts"),
            None,
            false,
        ),
        ("window.open('javascript:1', '_blank')", None, None, true),
        ("window.open('javascript:1', 'nobody')", None, None, true),
    ] {
        let (mut state, browser) = setup_frames();
        if let Some(flags) = flags {
            state
                .pipeline
                .runtime
                .set_sandbox_flags(parse_sandboxing_directive(flags));
        }
        activate_all(&mut state);
        eval(&mut state.pipeline, script);
        let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
        assert_eq!(
            opened_tabs(&browser),
            tab.into_iter().collect::<Vec<_>>(),
            "{script}, {flags:?}"
        );
        // The frame that a name finds gets a new document, so `#plain` is not compared.
        let [top, plain, boxed] = active(&mut state);
        assert_eq!([top, boxed], [!consumed; 2], "{script}, {flags:?}");
        assert!(!(consumed && plain), "{script}, {flags:?}");
    }
}

/// W20 d, a link.
#[test]
fn a_link_to_a_new_tab_consumes_before_its_scheme_is_refused() {
    for (href, tab) in [
        ("/x", Some("https://example.com/x")),
        ("javascript:1", None),
    ] {
        let (mut state, browser) = setup(&format!(
            "{FRAMES}<a id=\"l\" href=\"{href}\" target=\"_blank\" \
             style=\"display:block;width:100px;height:50px\"></a>"
        ));
        activate_all(&mut state);
        click(&mut state, "l");
        assert_eq!(
            opened_tabs(&browser),
            tab.into_iter().collect::<Vec<_>>(),
            "{href}"
        );
        assert_eq!(active(&mut state), [false; 3], "{href}");
    }
}
