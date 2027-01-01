//! The encoding of a document that is served as bytes (DOM §4.5), and the URLs that take
//! it (HTML §2.4.2 *encoding-parse a URL*).

use std::rc::Rc;

use elidex_net::broker::NetworkHandle;
use elidex_script_session::{take_window_opens, HostDriver};

use super::error_document_tests::click;
use super::navigation::{handle_navigate, HistoryCursorOp};
use super::test_support::{build_test_content_state_with_url, eval, probe_body_attr, settle, url};
use super::ContentState;
use crate::net_test_support::{bytes_handle, sent_requests, with_kana, LEGACY_ENCODINGS};

const PAGE: &str = "https://example.com/dir/page";
const UTF_8: &str = "%E3%81%82";

/// The page that the loader makes of `body`, and its network.
fn load(content_type: &str, body: Vec<u8>) -> (ContentState, Rc<NetworkHandle>) {
    let start = url("https://example.com/start");
    let mut state = build_test_content_state_with_url("<p>before</p>", start.clone()).0;
    state.nav_controller.push(start);
    let network = bytes_handle(&url(PAGE), content_type, body);
    state.pipeline.network_handle = Rc::clone(&network);
    assert!(handle_navigate(
        &mut state,
        &url(PAGE),
        HistoryCursorOp::Push,
        None
    ));
    (state, network)
}

/// [`load`] for `html` in each legacy encoding, with the query that `あ` gives in it.
fn in_each_encoding(html: &str, mut check: impl FnMut(ContentState, &NetworkHandle, &str)) {
    for (label, kana, query) in LEGACY_ENCODINGS {
        let content_type = format!("text/html;charset={label}");
        let (state, network) = load(&content_type, with_kana(html, kana));
        check(state, &network, query);
    }
}

/// The value of `expression` as a string, or the name and message of what it throws.
fn value(state: &mut ContentState, expression: &str) -> String {
    let script = format!(
        "{{ let r; try {{ r = String({expression}); }} \
         catch (e) {{ r = e.name + ': ' + e.message; }} \
         document.body.setAttribute('data-r', r); }}"
    );
    eval(&mut state.pipeline, &script);
    // The body of this document: a script can make another document with one.
    let page = &state.pipeline;
    let html = page
        .dom
        .first_child_with_tag(page.document, "html")
        .unwrap();
    let body = page.dom.first_child_with_tag(html, "body").unwrap();
    let shown = page.dom.get_attribute(body, "data-r");
    shown.expect("the script ran").to_scalar().into_owned()
}

#[test]
fn character_set_names_the_encoding_of_the_decoder() {
    const HTML: &str = "<!doctype html><body>";
    let mut utf_16 = vec![0xff, 0xfe];
    utf_16.extend(HTML.encode_utf16().flat_map(u16::to_le_bytes));
    let late = format!(
        "<!doctype html><meta charset=shift_jis><!--{}--><meta charset=euc-jp><body>",
        "x".repeat(1100)
    );
    for (what, content_type, body, expected) in [
        ("BOM", "text/html;charset=euc-jp", utf_16, "UTF-16LE"),
        ("header", "text/html;charset=euc-jp", HTML.into(), "EUC-JP"),
        (
            "meta",
            "text/html",
            "<!doctype html><meta charset=sjis><body>".into(),
            "Shift_JIS",
        ),
        ("default", "text/html", HTML.into(), "UTF-8"),
        ("late meta", "text/html", late.into(), "Shift_JIS"),
    ] {
        let (mut state, _network) = load(content_type, body);
        for name in ["characterSet", "charset", "inputEncoding"] {
            let shown = value(&mut state, &format!("document.{name}"));
            assert_eq!(shown, expected, "{what} {name}");
        }
    }
}

#[test]
fn a_clone_keeps_the_encoding_and_a_document_from_a_string_has_utf_8() {
    in_each_encoding("<!doctype html><body>", |mut state, _, _| {
        let own = value(&mut state, "document.characterSet");
        let copy = value(&mut state, "document.cloneNode(false).characterSet");
        assert_eq!(copy, own);
        let parsed = "new DOMParser().parseFromString('', 'text/html').characterSet";
        assert_eq!(value(&mut state, parsed), "UTF-8");
    });
}

#[test]
fn the_resources_of_a_page_take_its_encoding() {
    const HTML: &str = "<!doctype html>\
        <link rel=stylesheet href='c1?あ'><script src='s1?あ'></script>\
        <script async src='a1?あ'></script>\
        <base href='/b/'>\
        <link rel=stylesheet href='c2?あ'><script src='s2?あ'></script>\
        <script async src='a2?あ'></script>\
        <body><img src='i?あ'><iframe src='f?あ'></iframe>";
    in_each_encoding(HTML, |mut state, network, query| {
        settle(&mut state);
        let requests = sent_requests(network);
        let paths = [
            "dir/c1", "dir/s1", "dir/a1", "b/c2", "b/s2", "b/a2", "b/i", "b/f",
        ];
        for path in paths {
            let expected = format!("GET https://example.com/{path}?{query}");
            assert!(requests.contains(&expected), "{expected}: {requests:?}");
        }
        assert_eq!(requests.len(), 1 + paths.len(), "{requests:?}");
    });
}

#[test]
fn an_image_before_the_base_takes_the_encoding() {
    let html = "<!doctype html><img src='i?あ'><base href='/b/'><body>";
    in_each_encoding(html, |_, network, query| {
        let expected = format!("GET https://example.com/dir/i?{query}");
        assert_eq!(sent_requests(network)[1..], [expected]);
    });
}

#[test]
fn a_followed_link_takes_the_encoding() {
    let html = "<!doctype html><body>\
        <a id=t style='display:block;height:20px' href='n?あ'>a</a>";
    in_each_encoding(html, |mut state, network, query| {
        sent_requests(network);
        click(&mut state, "t");
        settle(&mut state);
        let expected = format!("GET https://example.com/dir/n?{query}");
        assert_eq!(sent_requests(network), [expected]);
    });
}

#[test]
fn the_action_of_a_form_takes_the_encoding() {
    let html = "<!doctype html><body><form method=post action='n?あ'>\
        <button id=t style='display:block;height:20px'>s</button></form>";
    in_each_encoding(html, |mut state, network, query| {
        sent_requests(network);
        click(&mut state, "t");
        settle(&mut state);
        let expected = format!("POST https://example.com/dir/n?{query}");
        assert_eq!(sent_requests(network), [expected]);
    });
}

#[test]
fn the_urls_that_a_script_gives_take_the_encoding() {
    in_each_encoding("<!doctype html><body>", |mut state, network, query| {
        let source = value(&mut state, "new EventSource('e?あ').url");
        assert_eq!(source, format!("https://example.com/dir/e?{query}"));
        // The error names the URL that was checked.
        let worker = value(&mut state, "new Worker('https://other.example/w?あ')");
        assert!(worker.starts_with("SecurityError"), "{worker}");
        let shown = format!("https://other.example/w?{query} ");
        assert!(worker.contains(&shown), "{worker}");

        let pushed = "(history.pushState(null, '', 'p?あ'), location.href)";
        let pushed = value(&mut state, pushed);
        assert_eq!(pushed, format!("https://example.com/dir/p?{query}"));

        sent_requests(network);
        let request = "var x = new XMLHttpRequest(); x.open('GET', 'x?あ'); x.send(); \
            var s = document.createElement('script'); s.src = 's?あ'; \
            document.body.appendChild(s)";
        eval(&mut state.pipeline, request);
        let mut requests = sent_requests(network);
        requests.sort();
        let expected = ["s", "x"].map(|at| format!("GET https://example.com/dir/{at}?{query}"));
        assert_eq!(requests, expected);

        eval(&mut state.pipeline, "window.open('o?あ')");
        let page = &mut state.pipeline;
        let opened: Vec<_> = take_window_opens(&mut page.dom, page.document)
            .iter()
            .map(|intent| format!("{intent:?}"))
            .collect();
        let expected = format!("https://example.com/dir/o?{query}");
        assert!(
            matches!(&opened[..], [open] if open.contains(&expected)),
            "{opened:?}"
        );

        eval(&mut state.pipeline, "location.href = 'l?あ'");
        settle(&mut state);
        let expected = format!("GET https://example.com/dir/l?{query}");
        assert_eq!(sent_requests(network), [expected]);
    });
}

#[test]
fn a_constructor_keeps_the_kind_and_the_order_of_its_errors() {
    in_each_encoding("<!doctype html><body>", |mut state, _, _| {
        for (expression, name) in [
            ("new Worker('')", "TypeError"),
            ("new Worker('https://[/')", "SyntaxError"),
            (
                "new XMLHttpRequest().open('TRACE', 'https://[/')",
                "SecurityError",
            ),
            (
                "new XMLHttpRequest().open('GET', 'https://[/')",
                "SyntaxError",
            ),
        ] {
            let shown = value(&mut state, expression);
            assert!(shown.starts_with(name), "{expression}: {shown}");
        }
    });
}

#[test]
fn a_url_that_is_only_parsed_takes_utf_8() {
    in_each_encoding("<!doctype html><body>", |mut state, network, _| {
        let request = value(&mut state, "new Request('r?あ').url");
        assert_eq!(request, format!("https://example.com/dir/r?{UTF_8}"));
        sent_requests(network);
        let calls = "fetch('f?あ').catch(() => {}); \
            navigator.serviceWorker.register('w?あ').catch(() => {})";
        eval(&mut state.pipeline, calls);
        let expected = format!("GET https://example.com/dir/f?{UTF_8}");
        assert_eq!(sent_requests(network), [expected]);
        let registered: Vec<_> = state
            .pipeline
            .runtime
            .drain_sw_client_requests()
            .iter()
            .map(|request| format!("{request:?}"))
            .collect();
        let expected = format!("\"https://example.com/dir/w?{UTF_8}\"");
        assert!(
            matches!(&registered[..], [one] if one.contains(&expected)),
            "{registered:?}"
        );
    });
}

#[test]
fn the_charset_of_a_script_is_for_its_body_alone() {
    let page = url(PAGE);
    let html = "<!doctype html><body><script charset=utf-8 src='/s?あ'></script>";
    let (_, kana, query) = LEGACY_ENCODINGS[0];
    let answer = |at: &url::Url, content_type: &str, body: Vec<u8>| {
        let mut response = super::document_network_tests::text_response(at, "");
        response.headers[0].1 = content_type.into();
        response.body = body.into();
        (at.clone(), Ok(response))
    };
    let script = url(&format!("https://example.com/s?{query}"));
    let source = "document.body.setAttribute('data-r', 'あ')";
    let network = Rc::new(NetworkHandle::mock_with_responses(vec![
        answer(&page, "text/html;charset=shift_jis", with_kana(html, kana)),
        answer(&script, "text/javascript", source.into()),
    ]));
    let start = url("https://example.com/start");
    let mut state = build_test_content_state_with_url("<p>before</p>", start.clone()).0;
    state.nav_controller.push(start);
    state.pipeline.network_handle = Rc::clone(&network);
    assert!(handle_navigate(
        &mut state,
        &page,
        HistoryCursorOp::Push,
        None
    ));
    settle(&mut state);
    assert_eq!(
        probe_body_attr(&state.pipeline, "data-r").as_deref(),
        Some("あ")
    );
}

#[test]
fn dom_parser_resources_do_not_start_page_requests() {
    for tail in ["", "</bad>"] {
        let (mut state, network) = load("text/html", b"<!doctype html><body>".to_vec());
        settle(&mut state);
        // Drain the navigation itself before observing the parser.
        let before = sent_requests(&network);
        assert_eq!(before, [format!("GET {PAGE}")]);
        let expression = format!(
            r"(() => {{
            const doc = new DOMParser().parseFromString(
                '<!doctype html><html><head><link rel=stylesheet href=sheet><script src=external></script></head><body><img src=image><iframe src=frame></iframe></body></html>{tail}', 'text/html');
            globalThis.parsed = doc;
            return doc.querySelectorAll('link,script,img,iframe').length;
        }})()"
        );
        assert_eq!(value(&mut state, &expression), "4");
        settle(&mut state);
        let extra = sent_requests(&network);
        assert!(extra.is_empty(), "tail {tail:?}: {extra:?}");
    }
}
