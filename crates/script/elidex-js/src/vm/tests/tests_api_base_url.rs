//! The API base URL of a Window (HTML §7.2.2.6): what the URL-taking APIs
//! parse a relative URL against, and which checks take the document's URL or
//! origin instead.

#![cfg(feature = "engine")]

use std::rc::Rc;
use std::time::{Duration, Instant};

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_net::broker::NetworkHandle;
use elidex_plugin::SecurityOrigin;
use elidex_script_session::SessionCore;
use url::Url;

use super::super::test_helpers::{bind_vm, take_navigation};
use super::super::value::JsValue;
use super::super::Vm;
use super::tests_worker::with_worker_vm;

const PARENT: &str = "https://parent.example/dir/page";

/// A Window document to bind: its URL, its about base URL, the `href` of a
/// `<base>` in its head, and the origin that replaces the URL's.
struct Page {
    url: &'static str,
    about_base: Option<&'static str>,
    base_href: Option<&'static str>,
    origin: Option<SecurityOrigin>,
}

impl Page {
    /// An `about:blank` document that a document at [`PARENT`] made.
    fn about_blank() -> Self {
        Self {
            url: "about:blank",
            about_base: Some(PARENT),
            base_href: None,
            origin: Some(creator_origin()),
        }
    }

    /// A document loaded from [`PARENT`].
    fn loaded(base_href: &'static str) -> Self {
        Self {
            url: PARENT,
            about_base: None,
            base_href: Some(base_href),
            origin: None,
        }
    }

    fn run(self, f: impl FnOnce(&mut Vm, &NetworkHandle)) {
        let mut vm = Vm::new();
        let mut session = SessionCore::new();
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let add = |dom: &mut EcsDom, parent: Entity, tag: &str| {
            let owner = dom.node_document_for_new_nodes(doc);
            let element = dom.create_element_with_owner(tag, Attributes::default(), owner);
            assert!(dom.append_child(parent, element));
            element
        };
        let html = add(&mut dom, doc, "html");
        let head = add(&mut dom, html, "head");
        add(&mut dom, html, "body");
        if let Some(href) = self.base_href {
            let base = add(&mut dom, head, "base");
            assert!(dom.set_attribute(base, "href", href).did_set);
        }
        if let Some(about_base) = self.about_base {
            let about_base = Url::parse(about_base).unwrap();
            let document_url = Url::parse(self.url).unwrap();
            elidex_dom_api::finish_parsed_document(&mut dom, doc, Some(about_base), &document_url);
        }
        let network = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
        vm.install_network_handle(Rc::clone(&network));
        #[allow(unsafe_code)]
        unsafe {
            bind_vm(&mut vm, &mut session, &mut dom, doc);
        }
        vm.inner.navigation.current_url = Url::parse(self.url).unwrap();
        if let Some(origin) = self.origin {
            vm.host_data().unwrap().set_origin(origin);
        }
        f(&mut vm, &network);
        vm.unbind();
    }
}

fn creator_origin() -> SecurityOrigin {
    SecurityOrigin::from_url(&Url::parse(PARENT).unwrap())
}

fn eval_string(vm: &mut Vm, src: &str) -> String {
    match vm.eval(src).unwrap() {
        JsValue::String(id) => vm.get_string(id),
        other => panic!("expected string, got {other:?} for `{src}`"),
    }
}

/// `"ok"`, or the name of the exception that `statement` throws.
fn thrown(vm: &mut Vm, statement: &str) -> String {
    eval_string(
        vm,
        &format!("try {{ {statement}; 'ok' }} catch (e) {{ e.name }}"),
    )
}

/// `"resolved"`, or the name of the reason that `promise` rejects with.
fn settled(vm: &mut Vm, promise: &str) -> String {
    vm.eval(&format!(
        "globalThis.__settled = 'pending'; ({promise}).then(\
            () => {{ globalThis.__settled = 'resolved'; }}, \
            e => {{ globalThis.__settled = e.name; }});"
    ))
    .unwrap();
    eval_string(vm, "globalThis.__settled")
}

/// The URL that `fetch(input)` requests.
fn fetched(vm: &mut Vm, network: &NetworkHandle, input: &str) -> Vec<String> {
    vm.eval(&format!("fetch('{input}').catch(() => {{}});"))
        .unwrap();
    network
        .drain_recorded_requests()
        .iter()
        .map(|request| request.url.to_string())
        .collect()
}

#[test]
fn push_state_parses_on_the_base_and_checks_against_the_url() {
    Page::about_blank().run(|vm, _| {
        let push =
            |vm: &mut Vm, url: &str| thrown(vm, &format!("history.pushState(null, '', '{url}')"));
        assert_eq!(push(vm, "about:blank#a"), "ok");
        assert_eq!(push(vm, ""), "ok");
        assert_eq!(push(vm, "/x"), "SecurityError");
        assert_eq!(push(vm, "#a"), "SecurityError");
    });
}

#[test]
fn service_worker_checks_take_the_client_url_and_origin() {
    Page::about_blank().run(|vm, _| {
        // Register: the client's creation URL is `about:blank`.
        assert_eq!(
            settled(vm, "navigator.serviceWorker.register('sw.js')"),
            "SecurityError"
        );
        assert_eq!(
            settled(vm, "navigator.serviceWorker.getRegistration('x')"),
            "resolved"
        );
    });
    Page {
        origin: Some(SecurityOrigin::opaque()),
        ..Page::about_blank()
    }
    .run(|vm, _| {
        assert_eq!(
            settled(vm, "navigator.serviceWorker.getRegistration('x')"),
            "SecurityError"
        );
    });
}

#[test]
fn a_worker_script_is_checked_against_the_document_origin() {
    let made = |vm: &mut Vm, url: &str| thrown(vm, &format!("new Worker('{url}').terminate()"));
    Page {
        base_href: Some("https://other.example/"),
        ..Page::about_blank()
    }
    .run(|vm, _| {
        assert_eq!(made(vm, "w.js"), "SecurityError");
        assert_eq!(made(vm, "https://parent.example/w.js"), "ok");
    });
    Page {
        url: "https://parent.example/p",
        about_base: None,
        base_href: None,
        origin: Some(SecurityOrigin::opaque()),
    }
    .run(|vm, _| {
        assert_eq!(made(vm, "w.js"), "SecurityError");
        assert_eq!(made(vm, "data:text/javascript,0"), "ok");
    });
}

/// A relative `<base href>` of a document loaded from a URL is frozen against
/// `about:blank`, so the document's URL is used. Changes with the
/// document-base-url umbrella's PR c2.
#[test]
fn a_loaded_document_with_a_relative_base_uses_its_url() {
    Page::loaded("/b/").run(|vm, network| {
        assert_eq!(fetched(vm, network, "x"), ["https://parent.example/dir/x"]);
        vm.eval("location.href = 'x';").unwrap();
        let navigation = take_navigation(vm).unwrap();
        assert_eq!(navigation.url, "https://parent.example/dir/x");
    });
}

#[test]
fn a_parsed_document_takes_no_base_from_an_about_document() {
    Page::about_blank().run(|vm, _| {
        assert_eq!(
            eval_string(
                vm,
                "new DOMParser().parseFromString('<a href=x>', 'text/html')\
                 .querySelector('a').href"
            ),
            "x"
        );
    });
}

#[test]
fn a_base_of_another_origin_is_the_base_but_not_the_client() {
    Page::loaded("https://other.example/b/").run(|vm, network| {
        assert_eq!(fetched(vm, network, "x"), ["https://other.example/b/x"]);
        assert_eq!(
            eval_string(vm, "new Request('x').url"),
            "https://other.example/b/x"
        );
        assert_eq!(
            settled(vm, "navigator.serviceWorker.getRegistration('x')"),
            "SecurityError"
        );
        assert_eq!(
            settled(
                vm,
                "navigator.serviceWorker.getRegistration('https://parent.example/dir/')"
            ),
            "resolved"
        );
        assert_eq!(
            thrown(vm, "history.pushState(null, '', 'x')"),
            "SecurityError"
        );
    });
}

/// An absolute `href` that is an `about:` URL gives the document's URL in a
/// document loaded from a URL. Changes with the document-base-url umbrella's
/// PR c2.
#[test]
fn a_loaded_document_with_an_about_base_uses_its_url_until_the_href_changes() {
    Page::loaded("about:blank").run(|vm, network| {
        assert_eq!(fetched(vm, network, "x"), ["https://parent.example/dir/x"]);
        assert_eq!(
            eval_string(vm, "new Request('x').url"),
            "https://parent.example/dir/x"
        );
        vm.eval("document.querySelector('base').setAttribute('href', 'https://other.example/b/');")
            .unwrap();
        assert_eq!(fetched(vm, network, "x"), ["https://other.example/b/x"]);
    });
}

/// `self.isSecureContext` of a worker that the Window makes.
fn worker_secure_context(vm: &mut Vm) -> String {
    vm.eval(
        "globalThis.__flag = 'pending';
         globalThis.__w = new Worker('data:text/javascript,postMessage(self.isSecureContext)');
         __w.onmessage = e => { globalThis.__flag = String(e.data); };",
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        vm.drain_worker_messages();
        let flag = eval_string(vm, "globalThis.__flag");
        if flag != "pending" || Instant::now() >= deadline {
            return flag;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A top-level document is a secure context by its own URL, and one with no URL
/// is at `about:blank` (Secure Contexts §3.2 step 1).
#[test]
fn a_worker_takes_the_secure_context_of_a_top_level_document() {
    for (url, secure) in [
        ("https://a.example/", "true"),
        ("http://a.example/", "false"),
        ("http://localhost/", "true"),
        ("about:blank", "true"),
    ] {
        let page = Page {
            url,
            about_base: None,
            base_href: None,
            origin: None,
        };
        page.run(|vm, _| assert_eq!(worker_secure_context(vm), secure, "{url}"));
    }
}

#[test]
fn register_takes_the_secure_context_from_the_top_level_creation_url() {
    let page = Page {
        url: "https://other.example/",
        about_base: None,
        base_href: None,
        origin: None,
    };
    page.run(|vm, _| {
        let host = vm.host_data().unwrap();
        let document = host.document();
        let top_level = Url::parse("http://parent.example/").unwrap();
        elidex_dom_api::set_top_level_creation_url(host.dom(), document, top_level);
        assert_eq!(
            settled(vm, "navigator.serviceWorker.register('sw.js')"),
            "SecurityError"
        );
    });
}

/// The `Referer` header of a `fetch` of a URL with the origin of [`PARENT`].
fn referer_of_fetch(vm: &mut Vm, network: &NetworkHandle) -> Option<String> {
    vm.eval("fetch('https://parent.example/dir/x').catch(() => {});")
        .unwrap();
    let requests = network.drain_recorded_requests();
    let [request] = &requests[..] else {
        panic!("{} requests", requests.len());
    };
    request
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("referer"))
        .map(|(_, value)| value.clone())
}

/// Referrer Policy §8.3 step 3, "client", step 2.2, for a Window; step 3 for a
/// worker.
#[test]
fn an_opaque_origin_gives_a_window_no_referrer() {
    for (origin, referer) in [
        (None, Some(PARENT.to_owned())),
        (Some(SecurityOrigin::opaque()), None),
    ] {
        let page = Page {
            url: PARENT,
            about_base: None,
            base_href: None,
            origin,
        };
        page.run(|vm, network| assert_eq!(referer_of_fetch(vm, network), referer));
    }

    let script = "https://parent.example/dir/w.js";
    with_worker_vm("", script, true, |vm| {
        vm.inner.navigation.current_url = Url::parse(script).unwrap();
        vm.host_data().unwrap().set_origin(SecurityOrigin::opaque());
        let network = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
        vm.install_network_handle(Rc::clone(&network));
        assert_eq!(referer_of_fetch(vm, &network), Some(script.to_owned()));
    });
}

/// HTML §8.5.1 step 3: the new document has the URL `about:srcdoc` and no about
/// base URL.
#[test]
fn a_parsed_document_takes_no_base_from_a_srcdoc_document() {
    let page = Page {
        url: "about:srcdoc",
        ..Page::about_blank()
    };
    page.run(|vm, _| {
        assert_eq!(
            eval_string(
                vm,
                "new DOMParser().parseFromString('<a href=x>', 'text/html')\
                 .querySelector('a').href"
            ),
            "x"
        );
    });
}

#[test]
fn websocket_reads_the_window_base_after_protocol_conversion() {
    Page::loaded("https://other.example/a/b/").run(|vm, _| {
        assert_eq!(
            eval_string(vm, "new WebSocket('../next').url"),
            "wss://other.example/a/next"
        );
        assert_eq!(
            eval_string(vm, "new WebSocket('next', [{toString() {
                document.querySelector('base').setAttribute('href', 'https://parent.example/after/');
                return 'chat';
            }}]).url"),
            "wss://parent.example/after/next"
        );
    });
}

#[test]
fn websocket_in_blank_documents_requires_a_usable_base_for_paths() {
    Page::about_blank().run(|vm, _| {
        assert_eq!(
            eval_string(vm, "new WebSocket('next').url"),
            "wss://parent.example/dir/next"
        );
    });
    Page {
        about_base: None,
        origin: None,
        ..Page::about_blank()
    }
    .run(|vm, _| {
        assert_eq!(thrown(vm, "new WebSocket('next')"), "SyntaxError");
        assert!(vm.host_data().unwrap().websocket_states.is_empty());
    });
}

#[test]
fn worker_websockets_still_require_absolute_urls() {
    let check = |vm: &mut Vm| {
        assert_eq!(thrown(vm, "new WebSocket('next')"), "SyntaxError");
    };
    with_worker_vm("", "https://parent.example/dir/w.js", true, check);
    super::tests_worker::with_service_worker_vm(check);
}
