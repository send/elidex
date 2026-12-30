//! The viewport of the document in an `<iframe>` is the content box of the element.

use std::time::{Duration, Instant};

use elidex_css::media::ColorScheme;
use elidex_plugin::Size;
use elidex_script_session::HostDriver;

use super::iframe::{self, BrowserToIframe, IframeHandle, IframeToBrowser, OutOfProcessIframe};
use super::test_support::{
    base, build_test_content_state_with_url, entity, eval, send, serve_page, url, Browser,
};
use super::ContentState;
use crate::ipc::BrowserToContent;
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

fn frame_with(attributes: &str, style: &str) -> String {
    format!(
        "<iframe id=f {attributes} style='border:3px solid;padding:7px;{style}' \
         srcdoc=\"{CHILD}\"></iframe>"
    )
}

fn frame(style: &str) -> String {
    frame_with("", style)
}

/// A script that sets a style property of the frame.
fn style(change: &str) -> String {
    format!("document.getElementById('f').style.{change}")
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

/// The first script of the document in the frame read the width 300, and the document was told
/// nothing, also after one more update.
fn assert_built_at_300(state: &mut ContentState) {
    state.page_changed();
    assert_eq!(read(state, ["first", "innerWidth"]), [300., 300.]);
    assert_eq!(read(state, ["n", "flips"]), [0., 0.]);
}

#[test]
fn a_parsed_frame_is_built_and_laid_out_at_its_content_box() {
    let (mut state, _browser) = page(&frame("width:300px;height:200px"));
    assert_built_at_300(&mut state);
    assert_eq!(
        read(&mut state, ["innerHeight", "narrow.matches ? 1 : 0"]),
        [200., 1.]
    );
    // The second block wraps, below a first one with the height of the media rule.
    let top = "document.getElementById('second').offsetTop";
    assert_eq!(read(&mut state, [top]), [70.]);
}

#[test]
fn a_frame_that_script_adds_is_built_at_its_box() {
    let (mut state, _browser) = page("<div id=d></div>");
    let html = frame("width:300px;height:200px").replace('\n', " ");
    update(
        &mut state,
        &format!("document.getElementById('d').innerHTML = `{html}`"),
    );
    assert_built_at_300(&mut state);
}

#[test]
fn a_document_that_a_changed_attribute_loads_is_built_at_the_box() {
    let (mut state, _browser) = page(&frame("width:300px;height:200px"));
    let old = child(&mut state).generation;
    update(
        &mut state,
        "{ const f = document.getElementById('f'); f.srcdoc += '<p>' }",
    );
    assert_ne!(child(&mut state).generation, old);
    assert_built_at_300(&mut state);
}

#[test]
fn a_lazy_frame_is_built_at_its_box() {
    let lazy = frame_with("loading=lazy", "width:300px;height:200px");
    let (mut state, _browser) = page(&format!("<div id=d style='height:5000px'></div>{lazy}"));
    // The frame is far below the viewport, so its document is still the initial about:blank.
    let blank = "typeof first === 'undefined' ? 1 : 0";
    assert_eq!(read(&mut state, [blank]), [1.]);
    update(&mut state, "document.getElementById('d').remove()");
    assert_built_at_300(&mut state);
}

/// What a link and a script that navigate the frame both call.
#[test]
fn a_document_that_a_navigation_loads_is_built_at_the_box() {
    let (mut state, _browser) = page(&frame("width:300px;height:200px"));
    let (target, element) = (base().join("child").unwrap(), entity(&state, "f"));
    let old = child(&mut state).generation;
    serve_page(&mut state, &target, CHILD);
    iframe::navigate_iframe(&mut state, element, &target);
    assert_ne!(child(&mut state).generation, old);
    assert_eq!(child(&mut state).viewport, Size::new(300., 200.));
    assert_built_at_300(&mut state);
}

/// `window.open` in the task that changed the box, or made the element.
#[test]
fn a_document_that_a_script_opens_in_a_changed_frame_is_built_at_its_new_box() {
    let html = frame_with("name=g", "width:300px;height:200px").replace('\n', " ");
    for (page_html, change) in [
        (html.clone(), style("width = '500px'")),
        (
            "<div id=d></div>".to_owned(),
            format!(
                "document.getElementById('d').innerHTML = `{html}`; {}",
                style("width = '500px'")
            ),
        ),
    ] {
        let (mut state, _browser) = page(&page_html);
        let target = base().join("child").unwrap();
        serve_page(&mut state, &target, CHILD);
        eval(
            &mut state.pipeline,
            &format!("{change}; window.open('{target}', 'g')"),
        );
        let opens = state.pipeline.runtime.take_pending_window_opens();
        super::navigation::route_window_opens(&mut state, opens);
        state.update_documents();
        assert_eq!(read(&mut state, ["first", "innerWidth"]), [500., 500.]);
        assert_eq!(read(&mut state, ["n", "flips"]), [0., 0.]);
    }
}

#[test]
fn resize_fires_once_for_a_change_and_not_for_the_same_size() {
    let (mut state, _browser) = page(&frame("width:300px;height:200px"));
    state.page_changed();
    update(&mut state, "document.body.append('x')");
    assert_eq!(read(&mut state, ["n", "flips"]), [0., 0.]);
    update(&mut state, &style("width = '500px'"));
    assert_eq!(read(&mut state, ["n", "seen", "flips"]), [1., 500., 1.]);
    let top = "document.getElementById('second').offsetTop";
    assert_eq!(read(&mut state, [top]), [0.]);
}

/// Without a box the document is built at the default size. The first box is a change.
#[test]
fn a_frame_that_gets_its_first_box_later_fires_resize() {
    let (mut state, _browser) = page(&frame("width:300px;height:200px;display:none"));
    assert_eq!(read(&mut state, ["first", "n"]), [1024., 0.]);
    update(&mut state, &style("display = ''"));
    assert_eq!(read(&mut state, ["n", "seen", "flips"]), [1., 300., 1.]);
}

#[test]
fn a_frame_that_loses_its_box_keeps_its_last_size() {
    let (mut state, _browser) = page(&frame("width:300px;height:200px"));
    update(&mut state, &style("display = 'none'"));
    update(&mut state, &style("width = '500px'"));
    assert_eq!(read(&mut state, ["innerWidth", "n"]), [300., 0.]);
    update(&mut state, &style("display = ''"));
    assert_eq!(read(&mut state, ["innerWidth", "n"]), [500., 1.]);
}

const USED: [&str; 2] = [
    "document.getElementById('v').offsetWidth",
    "document.getElementById('v').offsetHeight",
];

#[test]
fn viewport_units_follow_the_box() {
    let (mut state, _browser) = page(&frame("width:300px;height:200px"));
    let added = "document.body.insertAdjacentHTML('beforeend',
        '<div id=v style=\"width:50vw;height:50vh\"></div>')";
    eval(child(&mut state), added);
    state.update_documents();
    assert_eq!(read(&mut state, USED), [150., 100.]);
    update(&mut state, &style("width = '500px'"));
    update(&mut state, &style("height = '320px'"));
    assert_eq!(read(&mut state, USED), [250., 160.]);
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
        '<div id=v style=\"width:50vw;height:50vh;position:fixed;inset:10%\">a</div>\
         <div style=\"display:flex;height:100vmin;column-count:2\">a b</div>')";
    eval(child(&mut state), added);
    state.update_documents();
    assert_eq!(read(&mut state, USED), [150., 0.]);
    update(&mut state, &style("width = '0'"));
    assert_eq!(read(&mut state, ["innerWidth", "innerHeight"]), [0., 0.]);
    assert_eq!(read(&mut state, USED), [0., 0.]);
}

/// `innerWidth` is a `long`. Media queries and `visualViewport` have the size of the box.
#[test]
fn inner_width_is_whole_and_media_queries_read_the_fraction() {
    let (mut state, _browser) = page(&frame("width:300.5px;height:200.5px"));
    let whole = [
        "innerWidth",
        "innerHeight",
        "document.documentElement.clientWidth",
    ];
    assert_eq!(read(&mut state, whole), [301., 201., 301.]);
    let exact = [
        "visualViewport.width",
        "matchMedia('(min-width: 300.4px) and (max-width: 300.6px)').matches ? 1 : 0",
    ];
    assert_eq!(read(&mut state, exact), [300.5, 1.]);
}

/// HTML §8.1.7.3 "update the rendering" steps 2, 8 and 10. The documents share one log.
#[test]
fn every_frame_gets_resize_before_the_first_gets_a_media_query_change() {
    let one = |name: &str| {
        format!(
            "<iframe srcdoc=\"<script>
             const log = (what) => localStorage.setItem('log', (localStorage.getItem('log') || '') + what + ' ');
             const narrow = matchMedia('(max-width: 400px)');
             narrow.addEventListener('change', () => log('{name}-change'));
             addEventListener('resize', () => log('{name}-resize'))</script>\"></iframe>"
        )
    };
    let names = ["a", "b", "c", "d", "e", "g"];
    let frames = names.map(one).concat();
    let (mut state, _browser) = page(&format!(
        "<style id=s>iframe {{ width: 500px }}</style>{frames}"
    ));
    let set = "document.getElementById('s').textContent = 'iframe { width: 300px }'";
    update(&mut state, set);
    let expected = ["resize", "change"]
        .map(|what| names.map(|name| format!("{name}-{what} ")).concat())
        .concat();
    eval(
        &mut state.pipeline,
        &format!("{{ const got = localStorage.getItem('log'); if (got !== '{expected}') throw Error(got) }}"),
    );
}

fn show(state: &mut ContentState, visible: bool) {
    send(state, BrowserToContent::VisibilityChanged { visible });
}

/// HTML §8.1.7.3 "update the rendering" step 3 leaves out hidden documents.
#[test]
fn a_frame_of_a_hidden_page_is_told_once_when_it_is_visible() {
    let (mut state, _browser) = page(&frame("width:300px;height:200px"));
    show(&mut state, false);
    update(&mut state, &style("width = '500px'"));
    update(&mut state, &style("width = '450px'"));
    // The document has the size already.
    assert_eq!(
        read(&mut state, ["innerWidth", "narrow.matches ? 1 : 0"]),
        [450., 0.]
    );
    assert_eq!(read(&mut state, ["n", "flips"]), [0., 0.]);
    show(&mut state, true);
    assert_eq!(read(&mut state, ["n", "seen", "flips"]), [1., 450., 1.]);
    state.page_changed();
    assert_eq!(read(&mut state, ["n", "flips"]), [1., 1.]);
}

/// HTML §8.1.7.3 "update the rendering" steps 8 and 10, for a page and a frame that both got
/// another size while they were hidden.
#[test]
fn a_shown_page_and_its_frames_get_resize_before_one_gets_a_media_query_change() {
    assert_log_of_a_shown_page("", "page-resize frame-resize page-change frame-change ");
}

/// HTML §4.8.5: the document of a removed `<iframe>` is destroyed, so it is told nothing more, also
/// if the element is back in the page.
#[test]
fn a_frame_that_the_media_query_change_of_the_page_removes_gets_none() {
    for back in ["", "document.body.append(f)"] {
        let on_change = format!(
            "const f = document.querySelector('iframe');
             narrow.addEventListener('change', () => {{ f.remove(); {back} }})"
        );
        assert_log_of_a_shown_page(&on_change, "page-resize frame-resize page-change ");
    }
}

/// The events of a page and its frame, both of which got another size while they were hidden.
/// `more` is a script of the page.
#[track_caller]
fn assert_log_of_a_shown_page(more: &str, expected: &str) {
    let script = |name: &str| {
        format!(
            "const log = (what) => localStorage.setItem('log', (localStorage.getItem('log') || '') + what + ' ');
             const narrow = matchMedia('(max-width: 400px)');
             narrow.addEventListener('change', () => log('{name}-change'));
             addEventListener('resize', () => log('{name}-resize'))"
        )
    };
    let (mut state, _browser) = page(&format!(
        "<iframe style='width:100vw' srcdoc=\"<script>{}</script>\"></iframe><script>{};{more}</script>",
        script("frame"),
        script("page")
    ));
    show(&mut state, false);
    send(
        &mut state,
        BrowserToContent::SetViewport {
            width: 300.,
            height: 480.,
            seq: 1,
            color_scheme: ColorScheme::Light,
            dppx: 1.,
            facts_seq: 1,
            geometry: elidex_script_session::WindowGeometry::default(),
        },
    );
    show(&mut state, true);
    eval(
        &mut state.pipeline,
        &format!(
            "{{ const got = localStorage.getItem('log'); if (got !== '{expected}') throw Error(got) }}"
        ),
    );
}

/// The listener of the page puts the box back, so there is no change to tell.
#[test]
fn a_size_that_visibilitychange_puts_back_is_no_change() {
    for read_box in ["", "document.getElementById('f').offsetWidth"] {
        let (mut state, _browser) = page(&frame("width:300px;height:200px"));
        let back = style("width = '300px'");
        eval(
            &mut state.pipeline,
            &format!(
                "document.addEventListener('visibilitychange', () => {{
                     if (document.visibilityState === 'visible') {{ {back}; {read_box} }} }})"
            ),
        );
        show(&mut state, false);
        update(&mut state, &style("width = '500px'"));
        show(&mut state, true);
        assert_eq!(read(&mut state, ["n", "flips"]), [0., 0.], "{read_box:?}");
    }
}

#[test]
fn a_size_that_came_back_while_the_page_was_hidden_is_no_change() {
    let (mut state, _browser) = page(&frame("width:300px;height:200px"));
    show(&mut state, false);
    update(&mut state, &style("width = '500px'"));
    update(&mut state, &style("width = '300px'"));
    show(&mut state, true);
    assert_eq!(read(&mut state, ["n", "flips"]), [0., 0.]);
}

#[test]
fn a_hidden_page_is_told_of_its_size_and_facts_when_it_is_visible() {
    let (mut state, _browser) = page("<p>");
    eval(
        &mut state.pipeline,
        "globalThis.log = [];
         globalThis.dark = matchMedia('(prefers-color-scheme: dark)');
         dark.addEventListener('change', () => log.push('dark:' + dark.matches));
         addEventListener('resize', () => log.push('resize:' + innerWidth));
         document.addEventListener('visibilitychange', () => log.push(document.visibilityState))",
    );
    let log = |state: &mut ContentState| {
        eval(
            &mut state.pipeline,
            "globalThis.text = log.join(); log.length = 0",
        );
        state.pipeline.runtime.eval_string("text")
    };
    let geometry = elidex_script_session::WindowGeometry::default();
    show(&mut state, false);
    send(
        &mut state,
        BrowserToContent::SetViewport {
            width: 640.,
            height: 480.,
            seq: 1,
            color_scheme: ColorScheme::Dark,
            dppx: 1.,
            facts_seq: 1,
            geometry,
        },
    );
    assert_eq!(log(&mut state), "hidden");
    show(&mut state, true);
    assert_eq!(log(&mut state), "visible,resize:640,dark:true");
    show(&mut state, false);
    send(
        &mut state,
        BrowserToContent::SetDeviceFacts {
            color_scheme: ColorScheme::Light,
            dppx: 1.,
            facts_seq: 2,
            geometry,
        },
    );
    assert_eq!(log(&mut state), "hidden");
    show(&mut state, true);
    assert_eq!(log(&mut state), "visible,dark:false");
}

/// A page with a frame that has its own thread, loaded by the update that gave it a box.
fn page_with_frame_thread(html: &'static str) -> (ContentState, Browser) {
    let (mut state, browser) = page("<div></div>");
    let target = url("https://child.example/page");
    serve_page(&mut state, &target, html);
    update(
        &mut state,
        "{ const f = document.createElement('iframe'); f.id = 'f'; f.src = 'https://child.example/page';
           f.style.width = '300px'; f.style.height = '200px'; document.body.append(f) }",
    );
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
fn a_frame_thread_is_told_each_new_size_once() {
    let (mut state, _browser) = page_with_frame_thread("<p>");
    // Read what the page sends in place of the thread, which ends without its channel.
    let (parent, thread) = crate::ipc::channel_pair();
    drop(std::mem::replace(
        &mut thread_frame(&mut state).channel,
        parent,
    ));
    let told = |state: &mut ContentState, script: &str| -> Vec<Size> {
        update(state, script);
        state.page_changed();
        std::iter::from_fn(|| thread.try_recv().ok())
            .filter_map(|message| match message {
                BrowserToIframe::SetViewport(size) => Some(size),
                _ => None,
            })
            .collect()
    };
    // The thread built its document at the first size.
    assert_eq!(told(&mut state, ""), []);
    assert_eq!(told(&mut state, &style("display = 'none'")), []);
    assert_eq!(told(&mut state, &style("display = ''")), []);
    let flat = told(&mut state, &style("height = '0'"));
    assert_eq!(flat, [Size::new(300., 0.)]);
    state.iframes.destroy_all();
}

/// What the document in a frame thread posts to its parent about its viewport.
const REPORTER: &str = "<script>
    const narrow = matchMedia('(max-width: 400px)');
    const post = (what) => parent.postMessage(
        what + ':' + innerWidth + 'x' + innerHeight + ':' + narrow.matches, '*');
    post('first');
    narrow.addEventListener('change', () => post('change'));
    addEventListener('resize', () => post('resize'));
    </script>";

/// The next `count` posts of the frame, and what it posts up to three pictures later.
fn posts(state: &mut ContentState, count: usize) -> Vec<String> {
    let mut log = Vec::new();
    let mut pictures = 0;
    let deadline = Instant::now() + Duration::from_secs(5);
    while pictures < 3 && Instant::now() < deadline {
        let message = thread_frame(state)
            .channel
            .recv_timeout(Duration::from_millis(100));
        log.extend(state.iframes.inbox.take().into_iter().map(|(_, m)| m.data));
        if log.len() >= count && matches!(message, Ok(IframeToBrowser::Picture(_))) {
            pictures += 1;
        }
    }
    log
}

#[test]
fn a_document_in_a_frame_thread_is_built_at_its_box_and_told_of_a_change() {
    let (mut state, _browser) = page_with_frame_thread(REPORTER);
    state.page_changed();
    assert_eq!(posts(&mut state, 1), ["first:300x200:true"]);
    update(&mut state, &style("width = '500px'"));
    assert_eq!(
        posts(&mut state, 2),
        ["resize:500x200:false", "change:500x200:false"]
    );
    state.iframes.destroy_all();
}

#[test]
fn a_document_in_a_frame_thread_of_a_hidden_page_is_told_once() {
    let (mut state, _browser) = page_with_frame_thread(REPORTER);
    assert_eq!(posts(&mut state, 1), ["first:300x200:true"]);
    show(&mut state, false);
    update(&mut state, &style("width = '500px'"));
    update(&mut state, &style("width = '450px'"));
    assert_eq!(posts(&mut state, 0), [""; 0]);
    show(&mut state, true);
    assert_eq!(
        posts(&mut state, 2),
        ["resize:450x200:false", "change:450x200:false"]
    );
    state.iframes.destroy_all();
}
