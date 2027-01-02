//! What a frame's document takes from the browsing context: its URL, its
//! referrer source and its top-level creation URL.

use std::rc::Rc;
use std::time::{Duration, Instant};

use elidex_ecs::{AboutBaseUrl, SrcdocReferrerSource, TopLevelCreationUrl};
use elidex_net::broker::NetworkHandle;
use elidex_plugin::SecurityOrigin;
use elidex_script_session::HostDriver;

use super::iframe::{self, IframeHandle};
use super::test_support::{
    build_test_content_state_with_url, capture_routes, eval, iframe_entity, probe_attr,
    probe_body_attr, serve_page, url,
};
use super::{event_loop, ContentState};
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};
use crate::net_test_support::{page_with_headers, sent_requests};

const PARENT: &str = "https://parent.example/dir/page?q#f";

type Browser = LocalChannel<BrowserToContent, ContentToBrowser>;

/// A document whose requests, and those of its frames, `network` records and
/// refuses.
struct Parent {
    state: ContentState,
    network: Rc<NetworkHandle>,
    _browser: Browser,
}

impl Parent {
    /// A document at [`PARENT`].
    fn new(html: &str) -> Self {
        Self::at(PARENT, html)
    }

    fn at(page: &str, html: &str) -> Self {
        let (mut state, browser) = build_test_content_state_with_url(html, url(page));
        let network = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
        state.pipeline.network_handle = Rc::clone(&network);
        Self {
            state,
            network,
            _browser: browser,
        }
    }

    fn eval(&mut self, script: &str) {
        eval(&mut self.state.pipeline, script);
    }

    /// Appends a frame `id`, running `setup` on the element `f` first, and
    /// loads it.
    fn append(&mut self, id: &str, setup: &str) {
        self.eval(&format!(
            "{{ const f = document.createElement('iframe'); f.id = '{id}'; {setup}
                document.body.appendChild(f); }}"
        ));
        self.rescan();
    }

    fn rescan(&mut self) {
        iframe::rescan_iframes_by_diff(&mut self.state);
    }

    fn frame(&mut self, id: &str) -> &mut crate::PipelineResult {
        let element = super::test_support::entity(&self.state, id);
        match &mut self.state.iframes.get_mut(element).unwrap().handle {
            IframeHandle::InProcess(ip) => &mut ip.pipeline,
            IframeHandle::OutOfProcess(_) => panic!("expected an in-process frame"),
        }
    }

    /// Appends a `srcdoc` frame `id` with `markup`, running `setup` on the
    /// element `f` first.
    fn srcdoc(&mut self, id: &str, markup: &str, setup: &str) {
        self.append(id, &format!("{setup} f.srcdoc = `{markup}`;"));
    }

    /// The value of `expression` in the frame `id`, as a string.
    fn read(&mut self, id: &str, expression: &str) -> String {
        let frame = self.frame(id);
        eval(
            frame,
            &format!("document.body.setAttribute('data-r', String({expression}))"),
        );
        probe_body_attr(frame, "data-r").unwrap()
    }

    /// The requests that `script` in the frame `id` makes.
    fn requests_of(&mut self, id: &str, script: &str) -> Vec<String> {
        let _ = sent_requests(&self.network);
        eval(self.frame(id), script);
        sent_requests(&self.network)
    }

    /// The `Referer` header of each request that `script` in the frame `id`
    /// makes.
    fn referers_of(&mut self, id: &str, script: &str) -> Vec<Option<String>> {
        let _ = self.network.drain_recorded_requests();
        eval(self.frame(id), script);
        referers(&self.network)
    }
}

const FETCH_X: &str = "fetch('x').catch(() => {});";

/// The `Referer` header of each request that `network` got since the last call.
fn referers(network: &NetworkHandle) -> Vec<Option<String>> {
    network
        .drain_recorded_requests()
        .iter()
        .map(|request| {
            request
                .headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("referer"))
                .map(|(_, value)| value.clone())
        })
        .collect()
}

fn top_level_creation_url_of(pipeline: &crate::PipelineResult) -> Option<url::Url> {
    pipeline
        .dom
        .world()
        .get::<&TopLevelCreationUrl>(pipeline.document)
        .ok()
        .map(|c| c.0.clone())
}

#[test]
fn a_navigation_of_a_frame_thread_carries_the_top_level_creation_url() {
    let top = url("https://top.example/");
    let target = url("https://child.example/next");
    let (mut state, _browser) =
        build_test_content_state_with_url("<p></p>", url("https://child.example/"));
    let frame = &mut state.pipeline;
    elidex_dom_api::set_top_level_creation_url(&mut frame.dom, frame.document, top.clone());
    let (_parent, child) = crate::ipc::channel_pair();
    // The first build fails, the second succeeds.
    for (network, fails) in [
        (
            Rc::new(NetworkHandle::mock_with_responses(Vec::new())),
            true,
        ),
        (page_with_headers(&target, &[], "<p></p>"), false),
    ] {
        iframe::thread::handle_navigate(
            frame,
            &target,
            crate::DocumentActivation::new(false),
            &child,
            &capture_routes().0,
            &SecurityOrigin::from_url(&url("https://parent.example/")),
            |url, viewport, grant, inputs, storage| {
                crate::document_activation::prepare_url_with_handle(
                    url,
                    viewport,
                    grant,
                    inputs,
                    Rc::clone(&network),
                    std::sync::Arc::default(),
                    storage,
                )
            },
        );
        assert_eq!(frame.is_error_document(), fails);
        assert_eq!(top_level_creation_url_of(frame), Some(top.clone()));
    }
}

#[test]
fn an_error_document_has_the_top_level_creation_url_only() {
    let mut parent = Parent::new("<body></body>");
    parent.append("failed", "f.src = 'missing.html';");
    let frame = parent.frame("failed");
    assert!(frame.is_error_document());
    assert_eq!(
        frame.runtime.current_url(),
        Some(elidex_ecs::about_blank_url())
    );
    assert_eq!(top_level_creation_url_of(frame), Some(url(PARENT)));
    assert!(frame
        .dom
        .world()
        .get::<&AboutBaseUrl>(frame.document)
        .is_err());
    assert!(frame
        .dom
        .world()
        .get::<&SrcdocReferrerSource>(frame.document)
        .is_err());
}

/// `self.isSecureContext` of a worker that `frame` makes.
fn worker_secure_context(frame: &mut crate::PipelineResult) -> String {
    eval(
        frame,
        "globalThis.w = new Worker('data:text/javascript,postMessage(self.isSecureContext)');
         w.onmessage = e => document.body.setAttribute('data-r', String(e.data));",
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let _ = frame.pump_host_turn();
        if let Some(flag) = probe_body_attr(frame, "data-r") {
            return flag;
        }
        assert!(Instant::now() < deadline, "no answer from the worker");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_worker_of_a_frame_takes_the_secure_context_of_the_top_level() {
    for (page, secure) in [
        (PARENT, "true"),
        ("http://parent.example/dir/page", "false"),
    ] {
        let mut parent = Parent::at(page, "<body></body>");
        parent.append("a", "f.srcdoc = '<p></p>';");
        assert_eq!(worker_secure_context(parent.frame("a")), secure, "{page}");
    }
}

const FRAME_STORAGE_PAGE: &str = "<script>
    localStorage.setItem('frame', 'written');
    parent.postMessage(localStorage.getItem('frame'), '*');
</script>";

#[test]
fn frame_thread_keeps_initial_storage_in_its_vm() {
    let mut parent = Parent::new(
        "<body><div id='log' data-seen=''></div><script>onmessage = e =>
         document.getElementById('log').setAttribute('data-seen', e.data);</script>",
    );
    let child = url("https://child.example/");
    serve_page(&mut parent.state, &child, FRAME_STORAGE_PAGE);
    parent.append("f", "f.src = 'https://child.example/';");
    let state = &mut parent.state;
    let entry = state.iframes.get(iframe_entity(state)).unwrap();
    assert!(matches!(entry.handle, IframeHandle::OutOfProcess(_)));

    let deadline = Instant::now() + Duration::from_secs(5);
    while probe_attr(&state.pipeline, "log", "data-seen").as_deref() != Some("written") {
        assert!(
            Instant::now() < deadline,
            "the child did not read its write"
        );
        assert!(event_loop::pump_turn(state).is_continue());
    }
    state.iframes.destroy_all(&mut state.pipeline.dom);
    assert_eq!(
        state
            .web_storage
            .local_get(&child.origin().ascii_serialization(), "frame"),
        None
    );
}

#[test]
fn frame_thread_keeps_navigated_storage_in_its_vm() {
    let child = url("https://child.example/next");
    let (mut state, _browser) = build_test_content_state_with_url("<p>old</p>", url(PARENT));
    let (routes, posted) = capture_routes();
    let (_parent, channel) = crate::ipc::channel_pair();
    assert!(iframe::thread::handle_navigate(
        &mut state.pipeline,
        &child,
        crate::DocumentActivation::new(true),
        &channel,
        &routes,
        &SecurityOrigin::from_url(&url(PARENT)),
        |url, viewport, grant, inputs, storage| {
            assert!(storage.is_none());
            crate::document_activation::prepare_url_with_handle(
                url,
                viewport,
                grant,
                inputs,
                page_with_headers(url, &[], FRAME_STORAGE_PAGE),
                std::sync::Arc::default(),
                storage,
            )
        },
    ));
    assert_eq!(posted.try_recv().unwrap().data, "written");
    assert_eq!(
        state
            .web_storage
            .local_get(&child.origin().ascii_serialization(), "frame"),
        None
    );
}

/// The frame runs in a thread, where the test cannot evaluate a script, so the flag is
/// read from `register`, which rejects where it is false and waits where it is
/// true.
#[test]
fn a_frame_in_a_thread_takes_the_secure_context_of_the_top_level() {
    const CHILD: &str = "<script>navigator.serviceWorker.register('sw.js')\
        .catch(e => parent.postMessage(e.name, '*'));</script>";
    let (mut state, _browser) = build_test_content_state_with_url(
        "<div id='log' data-seen=''></div><script>onmessage = e => \
         document.getElementById('log').setAttribute('data-seen', e.data);</script>",
        url("http://parent.example/"),
    );
    let child = url("https://other.example/");
    serve_page(&mut state, &child, CHILD);
    eval(
        &mut state.pipeline,
        "{ const f = document.createElement('iframe'); f.src = 'https://other.example/';
           document.body.appendChild(f); }",
    );
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let entry = state.iframes.get(iframe_entity(&state)).unwrap();
    assert!(matches!(entry.handle, IframeHandle::OutOfProcess(_)));

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut seen = String::new();
    while seen.is_empty() && Instant::now() < deadline {
        assert!(event_loop::pump_turn(&mut state).is_continue());
        seen = probe_attr(&state.pipeline, "log", "data-seen").unwrap();
    }
    state.iframes.destroy_all(&mut state.pipeline.dom);
    assert_eq!(seen, "SecurityError");
}

/// A frame with an opaque origin and an `about:blank` frame send no `Referer`;
/// a `srcdoc` frame with its parent's origin does.
#[test]
fn an_opaque_origin_and_an_about_blank_url_give_no_referrer() {
    let mut parent = Parent::new("<body></body>");
    parent.append("plain", "f.srcdoc = '<p></p>';");
    parent.append(
        "sandboxed",
        "f.setAttribute('sandbox', 'allow-scripts'); f.srcdoc = '<p></p>';",
    );
    parent.append("blank", "");
    assert_eq!(
        parent.referers_of("plain", FETCH_X),
        [Some("https://parent.example/dir/page?q".to_owned())]
    );
    for id in ["sandboxed", "blank"] {
        assert_eq!(parent.referers_of(id, FETCH_X), [None], "{id}");
    }
}

/// Its initial script records the URL readers and the base readers.
const RECORD: &str = "<div id='p'></div><script>{
    const a = document.createElement('a'); a.href = 'x';
    document.getElementById('p').setAttribute('r', [document.URL, document.documentURI,
        location.href, location.protocol, location.origin, location.pathname, location.host,
        document.baseURI, a.href].join('|'));
}</script>";

/// Every reader of a base URL that a script has, with the input `x`.
const BASES: &str = "(() => {
    const a = document.createElement('a'); a.href = 'x';
    const source = new EventSource('x'); const sourceUrl = source.url; source.close();
    return [document.baseURI, a.href, new Request('x').url,
        Response.redirect('x').headers.get('location'), sourceUrl].join(' ');
})()";

/// The URL of the frame `id` is `about:srcdoc` from its first script on, and its
/// relative URLs are parsed on the URL of [`PARENT`].
#[track_caller]
fn assert_reads_as_srcdoc(parent: &mut Parent, id: &str, network: &NetworkHandle) {
    let x = "https://parent.example/dir/x";
    let recorded = [
        "about:srcdoc",
        "about:srcdoc",
        "about:srcdoc",
        "about:",
        "null",
        "srcdoc",
        "",
        PARENT,
        x,
    ]
    .join("|");
    assert_eq!(
        probe_attr(parent.frame(id), "p", "r"),
        Some(recorded),
        "{id}"
    );
    assert_eq!(
        parent.read(id, BASES),
        [PARENT, x, x, x, x].join(" "),
        "{id}"
    );
    let _ = sent_requests(network);
    eval(parent.frame(id), FETCH_X);
    assert_eq!(sent_requests(network), [format!("GET {x}")], "{id}");
}

#[test]
fn a_srcdoc_document_has_the_url_about_srcdoc_and_the_parent_base() {
    let mut parent = Parent::new("<body></body>");
    parent.srcdoc("plain", RECORD, "");
    parent.srcdoc(
        "sandboxed",
        RECORD,
        "f.setAttribute('sandbox', 'allow-scripts');",
    );
    let child = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
    iframe::CREDENTIALLESS_NETWORK.replace(Some(child.clone()));
    parent.srcdoc(
        "credentialless",
        RECORD,
        "f.setAttribute('credentialless', '');",
    );
    iframe::CREDENTIALLESS_NETWORK.take();
    let network = parent.network.clone();
    for id in ["plain", "sandboxed"] {
        assert_reads_as_srcdoc(&mut parent, id, &network);
    }
    assert_reads_as_srcdoc(&mut parent, "credentialless", &child);
    assert!(sent_requests(&network).is_empty());
    for id in ["sandboxed", "credentialless"] {
        assert!(
            matches!(parent.frame(id).runtime.origin(), SecurityOrigin::Opaque(_)),
            "{id}"
        );
    }
}

#[test]
fn a_base_element_in_a_srcdoc_frame_resolves_on_the_parent_base() {
    let mut parent = Parent::new("<body></body>");
    parent.srcdoc("a", "<head><base href='sub/'></head><body></body>", "");
    let sub = "https://parent.example/dir/sub/";
    assert_eq!(
        parent.read(
            "a",
            "[document.baseURI, document.querySelector('base').href].join(' ')"
        ),
        format!("{sub} {sub}")
    );
    assert_eq!(parent.requests_of("a", FETCH_X), [format!("GET {sub}x")]);
    eval(
        parent.frame("a"),
        "document.querySelector('base').remove();",
    );
    assert_eq!(parent.read("a", "document.baseURI"), PARENT);
}

#[test]
fn a_srcdoc_frame_has_the_origin_and_the_storage_of_its_parent() {
    let mut parent = Parent::new("<body></body>");
    parent.srcdoc("a", "<p></p>", "");
    eval(
        parent.frame("a"),
        "localStorage.setItem('k', 'from-srcdoc');",
    );
    parent.eval("document.body.setAttribute('data-r', localStorage.getItem('k'));");
    assert_eq!(
        probe_body_attr(&parent.state.pipeline, "data-r").as_deref(),
        Some("from-srcdoc")
    );
    let origin = parent.state.pipeline.runtime.origin();
    assert_eq!(parent.frame("a").runtime.origin(), origin);
}

#[test]
fn a_srcdoc_frame_takes_the_url_that_push_state_gave_the_parent() {
    let mut parent = Parent::new("<body></body>");
    parent.eval("history.pushState(null, '', '/new/p');");
    parent.srcdoc("a", "<p></p>", "");
    assert_eq!(
        parent.read("a", "document.baseURI"),
        "https://parent.example/new/p"
    );
}

#[test]
fn a_srcdoc_frame_keeps_its_base_when_the_parent_url_changes() {
    let mut parent = Parent::new("<body></body>");
    parent.srcdoc("a", "<p></p>", "");
    parent.eval("history.pushState(null, '', '/new/p');");
    assert_eq!(
        parent.requests_of("a", FETCH_X),
        ["GET https://parent.example/dir/x"]
    );
}

#[test]
fn a_lazy_srcdoc_frame_reads_the_parent_base_when_it_resumes() {
    let mut parent = Parent::new("<body></body>");
    parent.srcdoc("a", "<p></p>", "f.loading = 'lazy';");
    assert!(parent.state.iframes.has_lazy_pending());
    parent.eval("history.pushState(null, '', '/new/p');");
    parent.eval("document.getElementById('a').loading = 'eager';");
    parent.rescan();
    assert!(!parent.state.iframes.has_lazy_pending());
    assert_eq!(
        parent.read("a", "[document.URL, document.baseURI].join(' ')"),
        "about:srcdoc https://parent.example/new/p"
    );
}

#[test]
fn push_state_in_a_srcdoc_frame_changes_the_fragment_only() {
    let mut parent = Parent::new("<body></body>");
    parent.srcdoc("a", "<p></p>", "");
    let thrown = parent.read(
        "a",
        "['about:srcdoc#a', '', '/x', '#a'].map(url => {
            try { history.pushState(null, '', url); return 'ok'; } catch (e) { return e.name; }
        }).join(' ')",
    );
    assert_eq!(thrown, "ok ok SecurityError SecurityError");
}

/// A `srcdoc` document is cookie-averse (HTML §3.1.4), also where its origin is
/// opaque.
#[test]
fn a_srcdoc_frame_has_no_cookies() {
    let mut parent = Parent::new("<body></body>");
    let jar = std::sync::Arc::new(elidex_net::CookieJar::new());
    jar.set_cookie_from_script(&url(PARENT), "p=1");
    parent.state.pipeline.cookie_jar = Some(std::sync::Arc::clone(&jar));
    parent.srcdoc("plain", "<p></p>", "");
    parent.srcdoc(
        "sandboxed",
        "<p></p>",
        "f.setAttribute('sandbox', 'allow-scripts');",
    );
    for id in ["plain", "sandboxed"] {
        let read = parent.read(
            id,
            "(() => { try { document.cookie = 'a=1'; return '[' + document.cookie + ']'; }
                      catch (e) { return e.name; } })()",
        );
        assert_eq!(read, "[]", "{id}");
    }
    assert_eq!(jar.cookies_for_script(&url(PARENT)), "p=1");
    assert_eq!(jar.len(), 1);
}

#[test]
fn a_request_of_a_srcdoc_frame_has_the_parent_url_as_referrer() {
    let mut parent = Parent::new("<body></body>");
    parent.srcdoc("a", "<p></p>", "");
    assert_eq!(
        parent.referers_of("a", FETCH_X),
        [Some("https://parent.example/dir/page?q".to_owned())]
    );
}

/// The client's creation URL is `about:srcdoc`, whose origin is not the
/// script's.
#[test]
fn register_in_a_srcdoc_frame_rejects() {
    let mut parent = Parent::new("<body></body>");
    parent.srcdoc("a", "<p></p>", "");
    let frame = parent.frame("a");
    eval(
        frame,
        "navigator.serviceWorker.register('sw.js').then(
            () => document.body.setAttribute('data-r', 'resolved'),
            e => document.body.setAttribute('data-r', e.name));",
    );
    assert_eq!(
        probe_body_attr(frame, "data-r").as_deref(),
        Some("SecurityError")
    );
}

#[test]
fn a_storage_change_of_a_srcdoc_frame_names_about_srcdoc() {
    let mut parent = Parent::new("<body></body>");
    parent.srcdoc("a", "<p></p>", "");
    let frame = parent.frame("a");
    eval(frame, "localStorage.setItem('k', 'v');");
    let changes = frame.runtime.take_pending_storage_changes();
    let urls: Vec<_> = changes.iter().map(|change| change.url.as_str()).collect();
    assert_eq!(urls, ["about:srcdoc"]);
}

/// The parent of the inner frame is itself a `srcdoc` document: the inner one
/// takes its base and its referrer source, not its URL.
#[test]
fn a_srcdoc_frame_in_a_srcdoc_document_takes_the_outer_page_facts() {
    let mut parent = Parent::new("<body></body>");
    parent.srcdoc("outer", "<body></body>", "");
    let element = super::test_support::entity(&parent.state, "outer");
    let IframeHandle::InProcess(outer) = parent
        .state
        .iframes
        .remove(element, &mut parent.state.pipeline.dom)
        .unwrap()
        .handle
    else {
        panic!("expected an in-process frame")
    };
    parent.state.pipeline = outer.pipeline;
    parent.srcdoc("inner", "<p></p>", "");

    let inner = parent.frame("inner");
    assert_eq!(
        inner.runtime.current_url(),
        Some(elidex_ecs::about_srcdoc_url())
    );
    let world = inner.dom.world();
    let base = world.get::<&AboutBaseUrl>(inner.document).unwrap();
    assert_eq!(base.0, url(PARENT));
    let source = world.get::<&SrcdocReferrerSource>(inner.document).unwrap();
    assert_eq!(source.0, url(PARENT));
    assert_eq!(top_level_creation_url_of(inner), Some(url(PARENT)));
}

#[test]
fn srcdoc_noscript_uses_the_frames_scripting_flag() {
    let mut parent = Parent::new("<body></body>");
    for (id, setup, enabled) in [
        (
            "restricted",
            "f.setAttribute('sandbox', 'allow-same-origin');",
            false,
        ),
        (
            "enabled",
            "f.setAttribute('sandbox', 'allow-same-origin allow-scripts');",
            true,
        ),
    ] {
        parent.srcdoc(
            id,
            "<!doctype html><html><head></head><body><noscript><b>x</b></noscript></body></html>",
            setup,
        );
        // A restricted frame cannot run a script to report its own tree.
        let frame = parent.frame(id);
        assert_eq!(
            elidex_plugin::sandbox::scripting_enabled(frame.runtime.sandbox_flags()),
            enabled
        );
        let dom = &frame.dom;
        let html = dom.first_child_with_tag(frame.document, "html").unwrap();
        let body = dom.first_child_with_tag(html, "body").unwrap();
        let ns = dom.first_child_with_tag(body, "noscript").unwrap();
        let child = dom.get_first_child(ns).unwrap();
        assert_eq!(dom.get_next_sibling(child), None);
        if enabled {
            let text = dom.world().get::<&elidex_ecs::TextContent>(child).unwrap();
            assert_eq!(text.0, "<b>x</b>");
        } else {
            assert_eq!(dom.first_child_with_tag(ns, "b"), Some(child));
        }
    }
}
