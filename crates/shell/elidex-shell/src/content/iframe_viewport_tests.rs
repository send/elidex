//! The viewport of the document in an `<iframe>` is the content box of the element.

use std::time::{Duration, Instant};

use elidex_plugin::Size;

use super::iframe::{self, BrowserToIframe, IframeHandle, IframeToBrowser, OutOfProcessIframe};
use super::test_support::{
    base, build_test_content_state_with_url, entity, eval, serve_page, url, Browser,
};
use super::ContentState;
use crate::PipelineResult;

/// The document of a frame: `n` counts `resize`, `seen` is the width that the last one read,
/// `flips` counts the changes of a media query. Two blocks of 200px share a line from 400px.
const CHILD: &str = "<style>
    body { margin: 0; font-size: 0; line-height: 0 }
    i { display: inline-block; width: 200px; height: 50px }
    @media (max-width: 400px) { i { height: 70px } }
    </style><i></i><i id=second></i><script>
    globalThis.first = innerWidth;
    globalThis.n = 0;
    globalThis.seen = -1;
    globalThis.flips = 0;
    globalThis.narrow = matchMedia('(max-width: 400px)');
    narrow.addEventListener('change', () => { flips++ });
    addEventListener('resize', () => { n++; seen = innerWidth });
    </script>";

fn frame(style: &str) -> String {
    format!(
        "<iframe id=f style='border:3px solid;padding:7px;{style}' srcdoc=\"{CHILD}\"></iframe>"
    )
}

/// A page after its first update.
fn page(html: &str) -> (ContentState, Browser) {
    build_test_content_state_with_url(html, base())
}

fn child(state: &mut ContentState) -> &mut PipelineResult {
    let element = entity(state, "f");
    match &mut state.iframes.get_mut(element).unwrap().handle {
        IframeHandle::InProcess(ip) => &mut ip.pipeline,
        IframeHandle::OutOfProcess(_) => panic!("expected a frame of this thread"),
    }
}

/// The numbers that the expressions have in the document of the frame.
fn read<const N: usize>(state: &mut ContentState, expressions: [&str; N]) -> [f64; N] {
    let child = child(state);
    expressions.map(|expression| {
        eval(child, &format!("globalThis.read = {expression}"));
        child.runtime.eval_f64("read")
    })
}

/// Run `script` in the page, then one update.
fn update(state: &mut ContentState, script: &str) {
    eval(&mut state.pipeline, script);
    state.update_documents();
}

#[test]
fn the_frame_is_laid_out_and_answers_at_its_content_box() {
    let (mut state, _browser) = page(&frame("width:300px;height:200px"));
    assert!(!child(&mut state).needs_update());
    assert_eq!(
        read(&mut state, ["innerWidth", "innerHeight"]),
        [300., 200.]
    );
    assert_eq!(
        read(&mut state, ["narrow.matches ? 1 : 0", "flips"]),
        [1., 1.]
    );
    // The second block wraps, below a first one with the height of the media rule.
    let top = "document.getElementById('second').offsetTop";
    assert_eq!(read(&mut state, [top]), [70.]);
}

#[test]
fn resize_fires_once_for_a_change_and_not_for_the_same_size() {
    let (mut state, _browser) = page(&frame("width:300px;height:200px"));
    assert_eq!(read(&mut state, ["n", "seen"]), [1., 300.]);
    state.page_changed();
    update(&mut state, "document.body.append('x')");
    assert_eq!(read(&mut state, ["n"]), [1.]);
    update(
        &mut state,
        "document.getElementById('f').style.width = '500px'",
    );
    assert_eq!(read(&mut state, ["n", "seen", "flips"]), [2., 500., 2.]);
    let top = "document.getElementById('second').offsetTop";
    assert_eq!(read(&mut state, [top]), [0.]);
}

#[test]
fn a_box_of_the_size_that_the_document_has_fires_no_resize() {
    let (mut state, _browser) = page(&frame("width:1024px;height:768px"));
    assert_eq!(read(&mut state, ["n", "innerWidth"]), [0., 1024.]);
}

#[test]
fn a_frame_without_a_box_keeps_its_last_size() {
    let (mut state, _browser) = page(&frame("width:300px;height:200px"));
    update(
        &mut state,
        "document.getElementById('f').style.display = 'none';
         document.getElementById('f').style.width = '500px'",
    );
    assert_eq!(read(&mut state, ["innerWidth", "n"]), [300., 1.]);
    update(
        &mut state,
        "document.getElementById('f').style.display = ''",
    );
    assert_eq!(read(&mut state, ["innerWidth", "n"]), [500., 2.]);
}

#[test]
fn a_document_that_the_page_loads_again_gets_the_size() {
    let (mut state, _browser) = page(&frame("width:300px;height:200px"));
    let old = child(&mut state).generation;
    update(
        &mut state,
        "{ const f = document.getElementById('f'); f.srcdoc += '<p>' }",
    );
    assert_ne!(child(&mut state).generation, old);
    assert_eq!(read(&mut state, ["innerWidth", "n"]), [300., 1.]);
}

/// The page has no reason for an update of its own when a frame alone changes documents.
#[test]
fn a_new_document_gets_the_size_when_the_page_needs_no_update() {
    let (mut state, _browser) = page(&frame("width:300px;height:200px"));
    let (target, element) = (base().join("child").unwrap(), entity(&state, "f"));
    let old = child(&mut state).generation;
    serve_page(&mut state, &target, "<p>new");
    iframe::navigate_iframe(&mut state, element, &target);
    assert_ne!(child(&mut state).generation, old);
    assert_eq!(child(&mut state).viewport, Size::new(1024., 768.));
    assert!(!state.pipeline.needs_update());
    state.update_documents();
    assert_eq!(child(&mut state).viewport, Size::new(300., 200.));
    assert_eq!(read(&mut state, ["innerWidth"]), [300.]);
}

#[test]
fn a_frame_that_script_adds_has_the_size_in_the_same_update() {
    let (mut state, _browser) = page("<div id=d></div>");
    let html = frame("width:300px;height:200px").replace('\n', " ");
    update(
        &mut state,
        &format!("document.getElementById('d').innerHTML = `{html}`"),
    );
    assert_eq!(read(&mut state, ["innerWidth", "n"]), [300., 1.]);
}

#[test]
fn a_box_of_no_height_still_gives_the_width() {
    let (mut state, _browser) = page(&frame("width:300px;height:0"));
    assert_eq!(read(&mut state, ["innerWidth", "innerHeight"]), [300., 0.]);
    let queries = [
        "matchMedia('(max-height: 0px)').matches ? 1 : 0",
        "matchMedia('(min-aspect-ratio: 1/1)').matches ? 1 : 0",
        "matchMedia('(orientation: landscape)').matches ? 1 : 0",
    ];
    assert_eq!(read(&mut state, queries), [1., 1., 1.]);
    // Sizes that depend on the viewport, in a box without any extent.
    let added = "document.body.insertAdjacentHTML('beforeend',
        '<div style=\"width:50vw;height:50vh;position:fixed;inset:10%\">a</div>\
         <div style=\"display:flex;height:100vmin;column-count:2\">a b</div>')";
    eval(child(&mut state), added);
    update(&mut state, "document.getElementById('f').style.width = '0'");
    assert_eq!(read(&mut state, ["innerWidth", "innerHeight"]), [0., 0.]);
}

#[test]
fn frames_get_their_sizes_in_tree_order() {
    let one = |name: &str| {
        format!(
            "<iframe srcdoc=\"<script>addEventListener('resize', () => localStorage.setItem('log',
             (localStorage.getItem('log') || '') + '{name}'))</script>\"></iframe>"
        )
    };
    let frames: String = ["a", "b", "c", "d", "e", "g"].map(one).concat();
    let (mut state, _browser) = page(&format!("<style>iframe {{ width: 90px }}</style>{frames}"));
    eval(
        &mut state.pipeline,
        "{ const got = localStorage.getItem('log'); if (got !== 'abcdeg') throw Error(got) }",
    );
}

/// A page with a frame that has its own thread, before any update that knows the frame.
fn page_with_frame_thread(html: &'static str) -> (ContentState, Browser) {
    let (mut state, browser) = page("<div></div>");
    let target = url("https://child.example/page");
    serve_page(&mut state, &target, html);
    eval(
        &mut state.pipeline,
        "{ const f = document.createElement('iframe'); f.id = 'f'; f.src = 'https://child.example/page';
           f.style.width = '300px'; f.style.height = '200px'; document.body.append(f) }",
    );
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    (state, browser)
}

fn thread_frame(state: &mut ContentState) -> &mut OutOfProcessIframe {
    let element = entity(state, "f");
    match &mut state.iframes.get_mut(element).unwrap().handle {
        IframeHandle::OutOfProcess(oop) => oop,
        IframeHandle::InProcess(_) => panic!("expected a frame with its own thread"),
    }
}

#[test]
fn a_frame_thread_is_told_each_size_once() {
    let (mut state, _browser) = page_with_frame_thread("<p>");
    // Read what the page sends in place of the thread, which ends without its channel.
    let (parent, thread) = crate::ipc::channel_pair();
    drop(std::mem::replace(
        &mut thread_frame(&mut state).channel,
        parent,
    ));
    let told = |state: &mut ContentState, script: &str| -> Vec<(f32, f32)> {
        update(state, script);
        state.page_changed();
        std::iter::from_fn(|| thread.try_recv().ok())
            .filter_map(|message| match message {
                BrowserToIframe::SetViewport { width, height } => Some((width, height)),
                _ => None,
            })
            .collect()
    };
    let style = |change: &str| format!("document.getElementById('f').style.{change}");
    assert_eq!(told(&mut state, ""), [(300., 200.)]);
    assert_eq!(told(&mut state, &style("display = 'none'")), []);
    assert_eq!(told(&mut state, &style("display = ''")), []);
    assert_eq!(told(&mut state, &style("height = '0'")), [(300., 0.)]);
    state.iframes.destroy_all();
}

#[test]
fn a_document_in_a_frame_thread_sees_its_box() {
    let (mut state, _browser) = page_with_frame_thread(
        "<script>const narrow = matchMedia('(max-width: 400px)');
         narrow.addEventListener('change', () => parent.postMessage('flip:' + narrow.matches, '*'));
         addEventListener('resize', () => parent.postMessage(
             'resize:' + innerWidth + 'x' + innerHeight + ':' + narrow.matches, '*'));
         </script>",
    );
    state.page_changed();
    state.page_changed();
    let mut log = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut pictures = 0;
    // The pictures after the messages show that no second `resize` follows.
    while (log.len() < 2 || pictures < 3) && Instant::now() < deadline {
        let message = thread_frame(&mut state)
            .channel
            .recv_timeout(Duration::from_millis(100));
        if matches!(message, Ok(IframeToBrowser::Picture(_))) {
            pictures += 1;
        }
        log.extend(state.iframes.inbox.take().into_iter().map(|(_, m)| m.data));
    }
    state.iframes.destroy_all();
    assert_eq!(log, ["resize:300x200:true", "flip:true"]);
}
