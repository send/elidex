//! Shared test helpers for the content-thread test modules — spawning a content
//! thread over a test network broker, building a `ContentState` to drive on the
//! test thread, and the browser-channel observers / DOM probes those modules
//! assert against. This is the single canonical home: a sibling content test
//! module imports from here rather than re-declaring its own copy.

use elidex_script_session::HostDriver;

use super::frame_clock::test_clock::TestClock;
use super::iframe::{BrowserToIframe, IframeEntry, IframeHandle, IframeToBrowser, InProcessIframe};
use super::{spawn_content_thread, ContentState};
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};

/// A throwaway disk-backed [`WebStorageManager`] rooted at a unique temp dir, so
/// content-thread tests exercise the real construction-seam install path without
/// polluting (or reading) the shared platform profile. Tests that do not touch
/// `localStorage` simply never write to it.
pub(super) fn test_web_storage() -> std::sync::Arc<elidex_storage_core::WebStorageManager> {
    let dir = elidex_storage_core::ProfileRoot::temporary().unwrap();
    std::sync::Arc::new(elidex_storage_core::WebStorageManager::new(dir))
}

/// Create a `NetworkHandle` + `CookieJar` backed by a test broker.
/// Returns the `NetworkProcessHandle` so the caller keeps the broker alive.
pub(super) fn test_network() -> (
    elidex_net::broker::NetworkHandle,
    std::sync::Arc<elidex_net::CookieJar>,
    elidex_net::broker::NetworkProcessHandle,
) {
    let np = elidex_net::broker::spawn_network_process(elidex_net::NetClient::new());
    let nh = np.create_renderer_handle();
    let jar = std::sync::Arc::clone(np.cookie_jar());
    (nh, jar, np)
}

/// Spawn a content thread for tests with a **no-op** wake. The wake mechanism
/// itself (PR-A repaint-wake) is exercised by
/// `content_thread_wake_fires_on_display_list`; every other test only needs the
/// content thread to run, so it injects a do-nothing `WakeHandle`.
///
/// Spawns at the DEFAULT viewport (the window-less explicit choice, D6). Tests
/// whose initial scripts must observe a specific `innerWidth`/`matchMedia`
/// threshold spawn at that size instead via [`spawn_test_content_sized`].
pub(super) fn spawn_test_content(
    content: crate::ipc::LocalChannel<ContentToBrowser, BrowserToContent>,
    nh: elidex_net::broker::NetworkHandle,
    jar: std::sync::Arc<elidex_net::CookieJar>,
    html: String,
    css: String,
) -> std::thread::JoinHandle<()> {
    let viewport = elidex_plugin::Size::new(
        crate::DEFAULT_VIEWPORT_WIDTH,
        crate::DEFAULT_VIEWPORT_HEIGHT,
    );
    spawn_test_content_sized(content, nh, jar, html, css, viewport)
}

/// Spawn a content thread for tests at an **explicit** `viewport`. C1 seeds both
/// the JS bridge (`window.innerWidth`/`matchMedia`) and the CSS cascade from this
/// size in `run_scripts_and_finalize` **before** initial scripts run, so a test
/// asserting an initial-load `mql.matches` / `innerWidth` value must spawn at the
/// size that produces the intended state (e.g. below a `min-width` threshold to
/// later cross it on resize).
pub(super) fn spawn_test_content_sized(
    content: crate::ipc::LocalChannel<ContentToBrowser, BrowserToContent>,
    nh: elidex_net::broker::NetworkHandle,
    jar: std::sync::Arc<elidex_net::CookieJar>,
    html: String,
    css: String,
    viewport: elidex_plugin::Size,
) -> std::thread::JoinHandle<()> {
    // The content thread reads its build size from the cell (seq 0), so a test that
    // later sends a real `SetViewport` must tag it `seq ≥ 1` to clear the build's
    // high-water mark. See [`crate::ipc::ViewportCell`].
    let viewport_cell = crate::ipc::ViewportCell::new(viewport);
    spawn_content_thread(
        content,
        (nh, None),
        jar,
        test_web_storage(),
        html,
        css,
        viewport_cell,
        Box::new(|| {}),
    )
}

/// Shared setup **head** of the two `build_test_content_state*` builders: a
/// browser/content channel pair, a disconnected network handle, and the DEFAULT
/// viewport. Each builder constructs its own `PipelineResult` over these
/// (differing only in the `build_pipeline_*` entry point / cookie jar / URL),
/// then hands it to the shared [`finalize_test_content_state`] tail.
fn test_content_scaffold() -> (
    LocalChannel<BrowserToContent, ContentToBrowser>,
    LocalChannel<ContentToBrowser, BrowserToContent>,
    std::rc::Rc<elidex_net::broker::NetworkHandle>,
    elidex_plugin::Size,
) {
    let (browser, content) = crate::ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let nh = std::rc::Rc::new(elidex_net::broker::NetworkHandle::disconnected());
    let viewport = elidex_plugin::Size::new(
        crate::DEFAULT_VIEWPORT_WIDTH,
        crate::DEFAULT_VIEWPORT_HEIGHT,
    );
    (browser, content, nh, viewport)
}

/// Build a `ContentState` directly (over a disconnected network handle) for tests
/// that drive the content thread **synchronously on the test thread** — e.g.
/// iframe lifecycle, or `run_event_loop` shutdown handling (the pipeline is
/// `!Send`, so it cannot move to a spawned thread).
///
/// Returns the live browser channel end alongside the state so it stays in scope
/// — dropping it would disconnect the content channel.
pub(super) fn build_test_content_state(
    html: &str,
    css: &str,
) -> (
    ContentState,
    LocalChannel<BrowserToContent, ContentToBrowser>,
) {
    let (browser, content, nh, viewport) = test_content_scaffold();
    let jar = std::sync::Arc::new(elidex_net::CookieJar::new());
    let pipeline = crate::build_pipeline_interactive_with_network(
        html,
        css,
        nh,
        jar,
        test_web_storage(),
        viewport,
        crate::ipc::DeviceFacts::default(),
    );
    (
        finalize_test_content_state(content, pipeline, viewport, test_web_storage()),
        browser,
    )
}

/// Like [`build_test_content_state`], but with a top-level document **URL** —
/// so the parent pipeline carries a real tuple origin (`SecurityOrigin::from_url`)
/// and `state.pipeline.url` is `Some`. Iframe security tests use this: a
/// sandboxed child's opaque origin is only distinguishable from "inherited the
/// parent origin" when the parent origin is a tuple, which the srcdoc/blank
/// iframe build hands to the child pipeline as its origin, beside the parent's
/// base URL as its about base URL.
pub(super) fn build_test_content_state_with_url(
    html: &str,
    url: url::Url,
) -> (
    ContentState,
    LocalChannel<BrowserToContent, ContentToBrowser>,
) {
    let nh = elidex_net::broker::NetworkHandle::disconnected();
    build_test_content_state_with_network(html, url, &nh)
}

/// Like [`build_test_content_state_with_url`], with `nh` as the network of the shell
/// and of the document's scripts.
pub(super) fn build_test_content_state_with_network(
    html: &str,
    url: url::Url,
    nh: &elidex_net::broker::NetworkHandle,
) -> (
    ContentState,
    LocalChannel<BrowserToContent, ContentToBrowser>,
) {
    build_test_content_state_with_storage(html, url, nh, test_web_storage())
}

/// Like [`build_test_content_state_with_network`], with `web_storage` as the storage
/// manager.
pub(super) fn build_test_content_state_with_storage(
    html: &str,
    url: url::Url,
    nh: &elidex_net::broker::NetworkHandle,
    web_storage: std::sync::Arc<elidex_storage_core::WebStorageManager>,
) -> (
    ContentState,
    LocalChannel<BrowserToContent, ContentToBrowser>,
) {
    let (browser, content, _, viewport) = test_content_scaffold();
    let pipeline = crate::build_pipeline_interactive_shared(
        html,
        Some(url),
        elidex_text::FontDatabase::system(),
        crate::DocumentInput::for_test(nh),
        std::sync::Arc::new(crate::create_css_property_registry()),
        None,
        Some(std::sync::Arc::clone(&web_storage)),
        viewport,
        crate::ipc::DeviceFacts::default(),
        crate::DocumentActivation::new(true),
        // Top-level document: no frame security (origin derives from `url`).
        None,
    );
    (
        finalize_test_content_state(content, pipeline, viewport, web_storage),
        browser,
    )
}

/// Wrap a freshly built pipeline into a driveable `ContentState` — the shared
/// tail of [`build_test_content_state`] / [`build_test_content_state_with_url`].
///
/// Seeds the viewport cell at the build size (seq 0 / facts_seq 0) → high-water
/// marks 0, matching the `build_pipeline_*` size the pipeline was built at; a
/// test `SetViewport` then applies with `seq ≥ 1`, a `SetDeviceFacts` with
/// `facts_seq ≥ 1`. Scans initial iframes and renders once so the state is
/// ready to drive.
fn finalize_test_content_state(
    content: LocalChannel<ContentToBrowser, BrowserToContent>,
    pipeline: crate::PipelineResult,
    viewport: elidex_plugin::Size,
    web_storage: std::sync::Arc<elidex_storage_core::WebStorageManager>,
) -> ContentState {
    let viewport_cell = crate::ipc::ViewportCell::new(viewport);
    let mut state = ContentState::new(
        super::BrowserChannel::new(content, Box::new(|| {})),
        elidex_navigation::NavigationController::new(),
        pipeline,
        web_storage,
        viewport_cell,
        0,
        0,
    );
    super::iframe::scan_initial_iframes(&mut state);
    // The first opportunity is left for the test, whose listeners are not there yet.
    let clock = TestClock::start();
    state.frame_clock.last_opportunity = Some(super::frame_clock::now());
    state.page_changed();
    state.frame_clock.last_opportunity = None;
    drop(clock);
    state
}

/// The wait of a loop that took an opportunity just now.
pub(super) fn wait_after_opportunity(state: &mut ContentState) -> std::time::Duration {
    let _clock = TestClock::start();
    state.frame_clock.last_opportunity = Some(super::frame_clock::now());
    super::event_loop::idle_wait_timeout(state, std::time::Instant::now())
}

/// Serve one HTML response and record requests issued by this content state.
pub(super) fn serve_page(state: &mut ContentState, url: &url::Url, html: &'static str) {
    state.pipeline.network_handle =
        crate::net_test_support::redirected_page_handle(std::slice::from_ref(url), html);
}

/// Deliver queued child events and notify the parent without advancing
/// image requests, timers or rendering in the fixture.
pub(super) fn fire_frame_loads(state: &mut ContentState) {
    super::iframe::run_frame_tasks(state);
    super::iframe::deliver_frame_tasks(state, &mut crate::task_turn::TurnRender::default());
}

/// Serve one HTML response whose **final** URL (`landed`) differs from the requested
/// one (a single redirect, [`crate::net_test_support::redirected_page_handle`] with
/// the two-URL chain).
pub(super) fn serve_redirected_page(
    state: &mut ContentState,
    requested: &url::Url,
    landed: &url::Url,
    html: &'static str,
) {
    state.pipeline.network_handle =
        crate::net_test_support::redirected_page_handle(&[requested.clone(), landed.clone()], html);
}

/// The top-level document URL the content test modules build against.
pub(super) fn base() -> url::Url {
    url::Url::parse("https://example.com/").unwrap()
}

pub(super) fn url(s: &str) -> url::Url {
    url::Url::parse(s).unwrap()
}

/// Discard every message currently queued on the browser channel end so a later
/// measurement observes only post-drain sends.
pub(super) fn drain_browser(browser: &LocalChannel<BrowserToContent, ContentToBrowser>) {
    while browser.try_recv().is_ok() {}
}

/// The picture messages queued on the browser channel. A send with nothing new makes
/// none, so where the page's list was sent before the measured step, this cannot tell a
/// redundant send from none: [`take_send_calls`] can.
pub(super) fn count_pictures(browser: &LocalChannel<BrowserToContent, ContentToBrowser>) -> usize {
    sent(browser).len()
}

/// The pictures queued on the browser channel. Every queued message is taken.
pub(super) fn sent(browser: &Browser) -> Vec<elidex_render::PictureUpdate> {
    std::iter::from_fn(|| browser.try_recv().ok())
        .filter_map(|message| match message {
            ContentToBrowser::Picture(update) => Some(update),
            _ => None,
        })
        .collect()
}

/// The number of glyphs that a list paints.
pub(crate) fn glyphs(list: &elidex_render::DisplayList) -> usize {
    list.iter()
        .map(|item| match item {
            elidex_render::DisplayItem::Text { glyphs, .. } => glyphs.len(),
            _ => 0,
        })
        .sum()
}

/// Send what waits, as the start of a page does after its first update, and forget the
/// messages so far. A later turn then sends only what it changed.
pub(super) fn forget_sends(state: &mut ContentState) {
    state.send_picture();
    take_sends(state);
}

/// The messages of `send_picture` since the last take.
pub(super) fn take_sends(state: &mut ContentState) -> usize {
    std::mem::take(&mut state.picture_sends)
}

/// The calls of `send_picture` since the last take, with or without a message. A call for
/// a destroyed document does not count.
pub(super) fn take_send_calls(state: &mut ContentState) -> usize {
    std::mem::take(&mut state.picture_send_calls)
}

/// The updates of the page and of all its frames in this thread since the last take.
pub(super) fn take_updates(state: &mut ContentState) -> (u32, u32) {
    let frames = state
        .iframes
        .iter_mut()
        .map(|(_, entry)| match &mut entry.handle {
            super::iframe::IframeHandle::InProcess(ip) => {
                std::mem::take(&mut ip.pipeline.render_passes)
            }
            super::iframe::IframeHandle::OutOfProcess(_) => 0,
        })
        .sum();
    (std::mem::take(&mut state.pipeline.render_passes), frames)
}

/// The page's list in the next message, which must be a picture that has one.
#[track_caller]
pub(super) fn next_page_list(
    browser: &LocalChannel<BrowserToContent, ContentToBrowser>,
) -> std::sync::Arc<elidex_render::DisplayList> {
    match browser.recv_timeout(std::time::Duration::from_secs(5)) {
        Ok(ContentToBrowser::Picture(elidex_render::PictureUpdate {
            page: Some(list), ..
        })) => list,
        other => panic!("expected a picture with a page list: {other:?}"),
    }
}

/// Two same-document entries `[base, /a]` (shared `document_sequence`), cursor on
/// `/a`, so a `back()` resolves same-document and applies in place (no fetch).
///
/// Mirrors a production same-document `pushState('/a')` (`content/navigation.rs`
/// `apply_push_replace_state`): the active-document facts — pipeline URL + VM
/// current-URL + VM session-history `(index, length)` — track the cursor, so the
/// fixture never leaves the production-impossible state where `location` /
/// `history.length` / relative-URL resolution describe `base` while the cursor sits on
/// `/a` (Codex PR#469 R18).
pub(super) fn seed_same_document_pair(state: &mut ContentState) {
    let a = url::Url::parse("https://example.com/a").unwrap();
    state.nav_controller.push(base()); // index 0, base
    state.nav_controller.push_same_document(a.clone()); // index 1, /a
    state.pipeline.url = Some(a);
    state
        .pipeline
        .runtime
        .set_current_url(state.pipeline.url.clone());
    state.pipeline.runtime.set_session_history(
        state.nav_controller.current_index(),
        state.nav_controller.len(),
    );
}

/// The single `<iframe>` entity in the parent DOM (the one carrying `IframeData`)
/// — the shared handle both iframe-driving test modules resolve before asserting
/// on the loaded entry / lazy-pending state.
pub(super) fn iframe_entity(state: &ContentState) -> elidex_ecs::Entity {
    (&mut state
        .pipeline
        .dom
        .world()
        .query::<(elidex_ecs::Entity, &elidex_ecs::IframeData)>())
        .into_iter()
        .next()
        .map(|(e, _)| e)
        .expect("an <iframe> entity carrying IframeData should exist")
}

/// Read the value of an attribute on the `<div>` with the given `id` — the shared
/// DOM probe both content-thread test modules use to assert a script-driven
/// attribute mutation landed (after a `re_render` flush).
pub(super) fn probe_attr(pipeline: &crate::PipelineResult, id: &str, attr: &str) -> Option<String> {
    let entity = pipeline.dom.query_by_tag("div").into_iter().find(|&e| {
        pipeline
            .dom
            .world()
            .get::<&elidex_ecs::Attributes>(e)
            .is_ok_and(|a| a.get("id").is_some_and(|v| v == id))
    })?;
    read_attr(pipeline, entity, attr)
}

/// Read attribute `attr` of `entity` from `pipeline.dom`.
fn read_attr(
    pipeline: &crate::PipelineResult,
    entity: elidex_ecs::Entity,
    attr: &str,
) -> Option<String> {
    pipeline
        .dom
        .world()
        .get::<&elidex_ecs::Attributes>(entity)
        .ok()
        .and_then(|a| {
            a.get(attr)
                .map(|v| v.as_scalar().expect("scalar attribute fixture").to_owned())
        })
}

/// The loaded entry for the single iframe, which must be in-process.
pub(super) fn in_process_entry(state: &ContentState) -> &InProcessIframe {
    let entity = iframe_entity(state);
    let entry: &IframeEntry = state
        .iframes
        .get(entity)
        .expect("the iframe should have loaded an entry");
    match &entry.handle {
        IframeHandle::InProcess(ip) => ip,
        IframeHandle::OutOfProcess(_) => panic!("expected an in-process iframe entry"),
    }
}

/// Synthesize the `LoadedDocument` a successful fetch of `url` would produce
/// (the test network cannot produce a real one): `html` parsed with
/// `parse_progressive_str` (strict first, tolerant fallback), as the loader
/// parses a fetched document.
pub(super) fn synth_loaded(html: &str, url: &str) -> elidex_navigation::LoadedDocument {
    let mut parsed = elidex_html_parser::parse_progressive_str(
        elidex_html_parser::ParseDocumentOptions::PAGE,
        html,
    );
    let document_url = url::Url::parse(url).expect("test URL should parse");
    elidex_dom_api::finish_parsed_document(&mut parsed.dom, parsed.document, None, &document_url);
    elidex_navigation::prepare_inline_scripts(
        &mut parsed.dom,
        parsed.document,
        &parsed.scripts,
        elidex_plugin::SandboxingFlagSet::unsandboxed(),
        &document_url,
    );
    elidex_navigation::LoadedDocument {
        dom: parsed.dom,
        document: parsed.document,
        stylesheet_completions: Vec::new(),
        url: document_url,
        redirected: false,
        manifest_url: None,
    }
}

pub(super) fn capture_routes() -> (
    elidex_script_session::WindowRoutes,
    crossbeam_channel::Receiver<elidex_script_session::WindowMessage>,
) {
    use elidex_script_session::{NavigableId, WindowRoutes};
    let (tx, rx) = crossbeam_channel::unbounded();
    let parent = NavigableId::fresh();
    (
        WindowRoutes {
            parent: parent.clone(),
            top: parent.clone(),
            send: std::sync::Arc::new(move |message| {
                assert_eq!(message.target, parent);
                let _ = tx.send(message);
            }),
        },
        rx,
    )
}

/// Two frames prove the child ran even when no messages were expected.
pub(super) fn run_oop_and_collect_posts(entry: IframeEntry) -> Vec<(String, String)> {
    let IframeHandle::OutOfProcess(mut oop) = entry.handle else {
        panic!("expected an out-of-process iframe entry");
    };
    let (routes, rx) = capture_routes();
    oop.channel
        .send(BrowserToIframe::Activate {
            visible: true,
            routes,
        })
        .unwrap();
    let mut frames = 0_usize;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while frames < 2 && std::time::Instant::now() < deadline {
        match oop
            .channel
            .recv_timeout(std::time::Duration::from_millis(100))
        {
            Ok(IframeToBrowser::RequestFrame(generation)) => {
                oop.channel
                    .send(BrowserToIframe::FrameAdmission {
                        generation,
                        admitted: true,
                    })
                    .unwrap();
            }
            Ok(IframeToBrowser::Picture(_)) => frames += 1,
            Ok(IframeToBrowser::DocumentLoaded(_) | IframeToBrowser::WantsAnimationFrame(_))
            | Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
        }
    }
    assert!(
        frames >= 2,
        "the OOP iframe thread never produced two frames — pipeline build \
         failed or thread died"
    );
    let _ = oop.channel.send(BrowserToIframe::Shutdown);
    if let Some(thread) = oop.thread.take() {
        thread
            .join()
            .expect("OOP iframe thread should join cleanly");
    }
    rx.try_iter()
        .map(|msg| (msg.data, msg.origin.serialize()))
        .collect()
}

/// Build a top-level (main-document) pipeline for `html` at
/// `https://example.com/` through `crate::build_pipeline_from_loaded`, the
/// builder every URL-loaded document goes through, over [`test_network`].
/// Returns the broker handle with the pipeline so the broker outlives it.
/// Test support: no spec step.
pub(super) fn build_main_document(
    html: &str,
) -> (
    crate::PipelineResult,
    elidex_net::broker::NetworkProcessHandle,
) {
    let (nh, jar, np) = test_network();
    let pipeline = crate::build_pipeline_from_loaded(
        synth_loaded(html, "https://example.com/"),
        std::rc::Rc::new(nh),
        elidex_text::FontDatabase::system(),
        Some(jar),
        None,
        elidex_plugin::Size::new(
            crate::DEFAULT_VIEWPORT_WIDTH,
            crate::DEFAULT_VIEWPORT_HEIGHT,
        ),
        crate::ipc::DeviceFacts::default(),
        // Top-level document: no frame security (origin derives from the URL).
        None,
        None,
    );
    (pipeline, np)
}

/// Read attribute `attr` of the document's `<body>` element — a Rust-side
/// read of `pipeline.dom`, opening no script bracket. Test support: no spec
/// step.
pub(crate) fn probe_body_attr(pipeline: &crate::PipelineResult, attr: &str) -> Option<String> {
    let body = pipeline.dom.query_by_tag("body").into_iter().next()?;
    read_attr(pipeline, body, attr)
}

thread_local! {
    /// The in-memory clipboard that replaces the system clipboard in test
    /// builds (`event_handlers::{get,set}_clipboard_text`), so cut / paste cells
    /// are hermetic: one per test thread. Because it is thread-local it is **not**
    /// visible to the content loop spawned by `spawn_test_content` /
    /// `spawn_test_content_sized` (a different thread), so paste cells must use the
    /// in-thread harness (`build_test_content_state`).
    static TEST_CLIPBOARD: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

/// Write the test clipboard (the `set_clipboard_text` seam, and test setup).
pub(super) fn set_test_clipboard(text: &str) {
    TEST_CLIPBOARD.with(|c| *c.borrow_mut() = Some(text.to_owned()));
}

/// Read the test clipboard (the `get_clipboard_text` seam).
pub(super) fn test_clipboard_text() -> Option<String> {
    TEST_CLIPBOARD.with(|c| c.borrow().clone())
}

/// The browser-side end of a [`build_test_content_state`] pair.
pub(super) type Browser = LocalChannel<BrowserToContent, ContentToBrowser>;

/// The entity of the element with `id` (panics if absent).
pub(super) fn by_id(pipeline: &crate::PipelineResult, id: &str) -> elidex_ecs::Entity {
    pipeline
        .dom
        .find_by_id(pipeline.document, id)
        .unwrap_or_else(|| panic!("no element #{id}"))
}

/// [`by_id`] over a [`ContentState`]'s pipeline.
pub(super) fn entity(state: &ContentState, id: &str) -> elidex_ecs::Entity {
    by_id(&state.pipeline, id)
}

/// `eval_script`, asserting the script completed.
pub(crate) fn eval(p: &mut crate::PipelineResult, src: &str) {
    let r = p.eval_script(src);
    assert!(r.outcome.is_ok(), "eval failed: {src}: {:?}", r.error);
}

/// [`eval`] of a script that asks for a navigation or a window. What it asked waits on
/// the document.
pub(crate) fn eval_request(p: &mut crate::PipelineResult, src: &str) {
    eval(p, src);
    assert!(requests_wait(p), "nothing was requested: {src}");
}

/// Whether a request of script waits on the document.
pub(crate) fn requests_wait(p: &crate::PipelineResult) -> bool {
    elidex_script_session::has_outbound_requests(&p.dom, p.document)
}

/// Run the load of the document to its end. A navigation by script pushes an entry from
/// then on; before, it replaces one (HTML §7.2.4 *Location-object navigate* step 3).
pub(crate) fn finish_loading(p: &mut crate::PipelineResult) {
    let _ = p.pump_host_turn();
    assert!(p.dom.is_completely_loaded(p.document));
}

/// A user key press (`keydown`, no modifiers) at the focused element.
pub(super) fn user_key(state: &mut ContentState, k: &str) {
    super::event_handlers::handle_key(
        state,
        "keydown",
        k,
        "",
        false,
        crate::ipc::ModifierState::default(),
    );
}

/// What a press on `button` does after its `click`.
pub(super) fn press_button(state: &mut ContentState, button: elidex_ecs::Entity) {
    elidex_html_interaction::activate_button(state, button);
    super::activation_host::perform_form_request(state);
}

/// The logged events so far, comma-joined (`""` when none fired).
pub(super) fn event_log(p: &crate::PipelineResult) -> String {
    probe_body_attr(p, "data-log").unwrap_or_default()
}

/// The shared JS event-logger prelude: resets `__log` and defines
/// `listen(el, t, fmt?)`, which appends `fmt(t, e)` (default: `t`) to `__log` and
/// mirrors it into `<body data-log>`. A macro so test modules can `concat!` it
/// into their own `const` logger strings (each keeps only its list of watched
/// event types).
macro_rules! log_listener_js {
    () => {
        "globalThis.__log = []; \
    function listen(el, t, fmt) { \
      el.addEventListener(t, (e) => { \
        __log.push(fmt ? fmt(t, e) : t); \
        document.body.setAttribute('data-log', __log.join(',')); \
      }); \
    } "
    };
}
pub(super) use log_listener_js;

pub(super) fn send(state: &mut ContentState, message: BrowserToContent) {
    assert!(super::message_dispatch::handle_message(message, state));
}

/// Run what the document queued, three turns long.
pub(super) fn settle(state: &mut ContentState) {
    for _ in 0..3 {
        let _ = elidex_navigation::DrainCoordinator::drain_same_turn(state);
    }
}
