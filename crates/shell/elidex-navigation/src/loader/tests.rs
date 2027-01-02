use super::*;
use elidex_ecs::{Attributes, ScriptState};

pub(super) fn take_scripts(
    dom: &mut EcsDom,
    document: Entity,
) -> Vec<(Entity, elidex_script_element::ReadyScript)> {
    let parser = dom
        .world()
        .get::<&mut ScriptLists>(document)
        .unwrap()
        .parser
        .take()
        .unwrap();
    parser
        .ordinary
        .into_iter()
        .chain(parser.deferred)
        .map(|entity| {
            let ready = dom
                .world_mut()
                .remove_one::<elidex_script_element::ReadyScript>(entity)
                .unwrap();
            (entity, ready)
        })
        .collect()
}

// HTML §7.4.5, attempt to populate the history entry's document.
#[test]
fn fetch_redirect_steps_document_status() {
    let url = url::Url::parse("https://example.test/").unwrap();
    let response = elidex_net::Response {
        url: url.clone(),
        url_list: vec![url.clone()],
        headers: vec![("Content-Type".into(), "text/html".into())],
        version: elidex_net::HttpVersion::H1,
        status: 302,
        body: bytes::Bytes::from_static(b"<!doctype html><script>42</script>"),
        encoded_size: None,
        status_message: std::borrow::Cow::Borrowed(&[]),
        is_redirect_tainted: false,
        checked_cors: None,
    };
    let handle = NetworkHandle::mock_with_responses(vec![(url.clone(), Ok(response))]);
    let accepted = receive_document(&url, None, &handle)
        .unwrap()
        .accept(Embedding::TopLevel)
        .unwrap()
        .unwrap();
    let mut doc = publish_document(
        accepted,
        &handle,
        SandboxingFlagSet::unsandboxed(),
        &SecurityOrigin::from_url(&url),
        crate::AsyncScriptFetch::BeforePublication,
    );
    assert!(!doc.redirected);
    assert_eq!(doc.url, url);
    assert_eq!(
        take_scripts(&mut doc.dom, doc.document)[0].1.result(),
        &ScriptResult::Inline("42".into())
    );
}

/// The environment of a UTF-8 document at `base`.
pub(super) fn utf_8(base: &str) -> Arc<UrlEnvironment> {
    let base = url::Url::parse(base).unwrap();
    Arc::new(UrlEnvironment::new(base, DocumentEncoding::default()))
}

/// The base URLs of a parsed document at `https://example.test/`.
fn bases(parsed: &elidex_html_parser::ParseResult) -> ParserBases {
    let url = url::Url::parse("https://example.test/").unwrap();
    ParserBases::new(&parsed.dom, parsed.document, &url)
}

/// Parse `html` and resolve its scripts; `src` values stand for their text.
fn resolved(html: &str, sandbox_flags: SandboxingFlagSet) -> Vec<DomString> {
    let parsed = elidex_html_parser::parse_progressive_str(
        elidex_html_parser::ParseDocumentOptions::PAGE,
        html,
    );
    let bases = bases(&parsed);
    let mut dom = parsed.dom;
    resolve_scripts(
        &mut dom,
        parsed.document,
        &parsed.scripts,
        sandbox_flags,
        &bases,
        AsyncScriptFetch::BeforePublication,
        |src, _| {
            Some((
                if src == "missing" {
                    ScriptResult::FetchError
                } else {
                    ScriptResult::External(src.into())
                },
                false,
            ))
        },
    );
    take_scripts(&mut dom, parsed.document)
        .into_iter()
        .filter_map(|(_, script)| match script.result() {
            ScriptResult::Inline(text) | ScriptResult::External(text) => Some(text.clone()),
            ScriptResult::FetchError | ScriptResult::PreparationError => None,
        })
        .collect()
}

/// The same body for the strict and the tolerant parser.
fn both_tiers(body: &str) -> [String; 2] {
    [
        format!("<!DOCTYPE html><html><head></head><body>{body}</body></html>"),
        body.to_owned(),
    ]
}

#[test]
fn deferred_scripts_run_last() {
    for html in both_tiers(
        "<script src=one defer></script><script src=two></script>\
         <script src=three defer></script><script>four</script>",
    ) {
        assert_eq!(
            resolved(&html, SandboxingFlagSet::unsandboxed()),
            ["two", "four", "one", "three"]
        );
    }
}

#[test]
fn a_logged_reference_has_no_username_or_password() {
    let environment = utf_8("https://user:pw@example.com/a/");
    let shown = |reference: &str| display_parsed(environment.parse(reference));
    assert_eq!(shown("b.css?q"), "https://example.com/a/b.css?q");
    assert_eq!(shown("//u:p@cdn.example/c.js"), "https://cdn.example/c.js");
    assert_eq!(shown("https://u:secret@[/x"), "an invalid URL");
}

#[test]
fn the_error_for_a_reference_that_does_not_parse_does_not_repeat_it() {
    let environment = utf_8("https://example.com/");
    let error = link::request(
        &environment,
        "https://u:secret@[/x",
        CrossOrigin::Missing,
        &SecurityOrigin::from_url(environment.base()),
    )
    .unwrap_err();
    assert!(!error.to_string().contains("secret"), "{error}");
}

#[test]
fn only_external_scripts_are_deferred_and_async_wins() {
    for html in both_tiers(
        "<script defer>1</script><script src=2 async defer></script>\
         <script src=5 defer></script><script async>3</script><script>4</script>",
    ) {
        assert_eq!(
            resolved(&html, SandboxingFlagSet::unsandboxed()),
            ["1", "2", "3", "4", "5"]
        );
    }
}

#[test]
fn svg_script_is_fetched_by_href_and_its_text_ignored() {
    for html in both_tiers(
        "<svg><script href=one>x</script><script xlink:href=two>x</script>\
         <script href=three /><script href=missing>x</script>\
         <script href=four xlink:href=no /><script xlink:href=no href=five />\
         <script href='' xlink:href=no /></svg>",
    ) {
        assert_eq!(
            resolved(&html, SandboxingFlagSet::unsandboxed()),
            ["one", "two", "three", "four", "five"]
        );
    }
}

#[test]
fn adjacent_html_prepares_only_the_document_script() {
    for markup in ["<script>b</script>", "<script>b</script></stray>"] {
        let parsed = elidex_html_parser::parse_progressive_str(
            elidex_html_parser::ParseDocumentOptions::PAGE,
            "<!DOCTYPE html><html><head></head><body><script>a</script></body></html>",
        );
        let (mut dom, document) = (parsed.dom, parsed.document);
        let original = parsed.scripts[0];
        let body = dom.query_by_tag("body")[0];
        let record = elidex_script_session::apply_insert_adjacent_html(
            &mut dom,
            body,
            "beforeend",
            &markup.into(),
            elidex_script_session::ScriptingContext::Bound {
                document,
                flags: elidex_plugin::SandboxingFlagSet::unsandboxed(),
            },
        )
        .unwrap()
        .unwrap();
        let [inserted] = record.added_nodes[..] else {
            panic!("expected one script");
        };
        assert!(dom.is_connected(inserted));
        assert_eq!(
            *dom.world().get::<&ScriptState>(inserted).unwrap(),
            ScriptState::parsed_in_fragment()
        );
        prepare_inline_scripts(
            &mut dom,
            document,
            &[original, inserted],
            SandboxingFlagSet::unsandboxed(),
            &elidex_ecs::about_blank_url(),
        );
        let scripts = take_scripts(&mut dom, document);
        assert_eq!(scripts.len(), 1);
        assert_eq!(scripts[0].0, original);
    }
}

/// A script of a template is prepared with the page, and starts once it or
/// a clone of it is in the document.
#[test]
fn template_script_runs_once_for_each_clone_and_once_itself() {
    for html in both_tiers("<template><script>a</script></template>") {
        let parsed = elidex_html_parser::parse_progressive_str(
            elidex_html_parser::ParseDocumentOptions::PAGE,
            &html,
        );
        let (mut dom, document) = (parsed.dom, parsed.document);
        let run = |dom: &mut EcsDom, script| {
            let flags = SandboxingFlagSet::unsandboxed();
            prepare_inline_scripts(
                dom,
                document,
                &[script],
                flags,
                &elidex_ecs::about_blank_url(),
            );
            take_scripts(dom, document).len()
        };
        let [script] = parsed.scripts[..] else {
            panic!("one script")
        };
        assert_eq!(run(&mut dom, script), 0);
        let state = (*dom.world().get::<&ScriptState>(script).unwrap()).clone();
        assert_eq!(state, ScriptState::default());

        let template = dom.query_by_tag("template")[0];
        let contents = dom.template_contents_fragment(template).unwrap();
        let body = dom.query_by_tag("body")[0];
        for _ in 0..2 {
            let owner = dom.node_document_for_new_nodes(body);
            let clone = dom.clone_subtree(contents, &mut Vec::new(), owner).unwrap();
            let clone = dom.children(clone)[0];
            assert!(dom.append_child(body, clone));
            assert_eq!(run(&mut dom, clone), 1);
            assert_eq!(run(&mut dom, clone), 0);
        }
        assert!(dom.append_child(body, script));
        assert_eq!(run(&mut dom, script), 1);
    }
}

#[test]
fn scripts_of_declarative_shadow_trees_run_in_markup_order() {
    for html in both_tiers(
        "<div><script>one</script><template shadowrootmode=open>\
         <script>two</script></template><script>three</script></div>",
    ) {
        assert_eq!(
            resolved(&html, SandboxingFlagSet::unsandboxed()),
            ["one", "two", "three"]
        );
    }
}

#[test]
fn parser_script_fetch_failure_keeps_its_place() {
    let parsed = elidex_html_parser::parse_progressive_str(
        elidex_html_parser::ParseDocumentOptions::PAGE,
        "<script>a</script><script src=missing></script><script>b</script>",
    );
    let bases = bases(&parsed);
    let mut dom = parsed.dom;
    resolve_scripts(
        &mut dom,
        parsed.document,
        &parsed.scripts,
        SandboxingFlagSet::unsandboxed(),
        &bases,
        AsyncScriptFetch::BeforePublication,
        |_, _| Some((ScriptResult::FetchError, false)),
    );
    let scripts = take_scripts(&mut dom, parsed.document);
    assert_eq!(scripts.len(), 3);
    assert_eq!(scripts[1].0, parsed.scripts[1]);
    assert_eq!(scripts[1].1.result(), &ScriptResult::FetchError);
}

#[test]
fn only_successful_scripts_supply_source_text() {
    for html in both_tiers(
        "<template><script>a</script></template><script type=x>b</script>\
         <script src=missing></script><script></script><script>c</script>",
    ) {
        assert_eq!(resolved(&html, SandboxingFlagSet::unsandboxed()), ["c"]);
    }
}

#[test]
fn script_without_end_tag_neither_runs_nor_is_fetched() {
    for html in [
        "<script>a</script><script>b",
        "<script>a</script><script src=b>",
    ] {
        assert_eq!(resolved(html, SandboxingFlagSet::unsandboxed()), ["a"]);
    }
}

#[test]
fn sandboxed_document_runs_and_fetches_nothing() {
    let parsed = elidex_html_parser::parse_progressive_str(
        elidex_html_parser::ParseDocumentOptions::PAGE,
        "<script src=a></script><script>b</script>",
    );
    let bases = bases(&parsed);
    let mut dom = parsed.dom;
    let flags = elidex_plugin::parse_sandboxing_directive("");
    resolve_scripts(
        &mut dom,
        parsed.document,
        &parsed.scripts,
        flags,
        &bases,
        AsyncScriptFetch::BeforePublication,
        |src, _| panic!("fetched {src}"),
    );
    assert!(take_scripts(&mut dom, parsed.document).is_empty());
}

#[test]
fn inline_source_keeps_dom_units_until_vm_input() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let script = dom.create_element_ownerless_fixture("script", Attributes::default());
    assert!(dom.append_child(doc, script));
    for units in [vec![39, 0xd83d], vec![0xde00, 0xd800, 39]] {
        let text = dom.create_text_ownerless_fixture(DomString::from_units(units));
        assert!(dom.append_child(script, text));
    }
    prepare_inline_scripts(
        &mut dom,
        doc,
        &[script],
        SandboxingFlagSet::unsandboxed(),
        &elidex_ecs::about_blank_url(),
    );
    let scripts = take_scripts(&mut dom, doc);
    let ScriptResult::Inline(text) = scripts[0].1.result() else {
        panic!()
    };
    assert_eq!(
        text.units().collect::<Vec<_>>(),
        [39, 0xd83d, 0xde00, 0xd800, 39]
    );
    assert_eq!(text.to_scalar(), "'😀�'");
}

fn mime_record_document(content_type: &str, body: &'static [u8]) {
    let url = url::Url::parse("https://example.test/").unwrap();
    let response = elidex_net::Response {
        url: url.clone(),
        url_list: vec![url.clone()],
        headers: vec![("Content-Type".into(), content_type.into())],
        version: elidex_net::HttpVersion::H1,
        status: 200,
        body: bytes::Bytes::from_static(body),
        encoded_size: None,
        status_message: std::borrow::Cow::Borrowed(&[]),
        is_redirect_tainted: false,
        checked_cors: None,
    };
    let handle = NetworkHandle::mock_with_responses(vec![(url.clone(), Ok(response))]);
    let accepted = receive_document(&url, None, &handle)
        .unwrap()
        .accept(Embedding::TopLevel)
        .unwrap()
        .unwrap();
    let mut doc = publish_document(
        accepted,
        &handle,
        SandboxingFlagSet::unsandboxed(),
        &SecurityOrigin::from_url(&url),
        crate::AsyncScriptFetch::BeforePublication,
    );
    assert_eq!(
        take_scripts(&mut doc.dom, doc.document)[0].1.result(),
        &ScriptResult::Inline("あ".into()),
        "{content_type}"
    );
}

const UTF8_PAGE: &[u8] = "<!doctype html><meta charset=utf-8><script>あ</script>".as_bytes();

#[test]
fn mime_record_html_parameter_names() {
    mime_record_document("text/html;1234567é", UTF8_PAGE);
}

#[test]
fn mime_record_html_charset() {
    for value in [
        r#"text/html;x="a;charset=shift_jis;b""#,
        r#"text/html; CHARSET="UTF-8""#,
        "text/html;boundary=something;Charset=utf-8",
        "text/html;charset=shift_jis, text/html;charset=utf-8",
    ] {
        mime_record_document(value, UTF8_PAGE);
    }
}

#[test]
fn mime_record_html_header_precedes_meta() {
    mime_record_document(
        "text/html; Charset=\"Shift_JIS\", text/html",
        b"<!doctype html><meta charset=utf-8><script>\x82\xa0</script>",
    );
}

#[test]
fn load_error_display() {
    let err = LoadError::InvalidUrl("bad url".to_string());
    assert!(err.to_string().contains("bad url"));
}

#[test]
fn load_error_from_net_error() {
    let net_err = NetError::new(elidex_net::NetErrorKind::Timeout, "timed out");
    let err: LoadError = net_err.into();
    assert!(matches!(err, LoadError::Network(_)));
}

#[test]
fn a_link_in_an_svg_names_no_manifest() {
    // The search is breadth first, so the link of the document is the deeper one.
    let html = "<svg><link rel=manifest href=/a></link></svg>\
                <div><p><link rel=manifest href=/b></p></div>";
    let parsed = elidex_html_parser::parse_progressive_str(
        elidex_html_parser::ParseDocumentOptions::PAGE,
        html,
    );
    let environment = utf_8("https://example.test/");
    let found = extract_manifest_url(&parsed.dom, parsed.document, &environment);
    assert_eq!(found, environment.base().join("/b").ok());
}

#[test]
fn local_request_limit_precedes_document_resource_decode() {
    let process = elidex_net::broker::spawn_network_process(elidex_net::NetClient::new());
    let (_root, main) = process.create_root();
    let request = || elidex_net::make_get_request("data:text/plain,ok".parse().unwrap());
    let full = main.test_hold_tree_metadata();
    let calls = elidex_net::data_url::test_decode_calls;
    let before = calls();
    assert!(fetch_url(request(), &main).is_err());
    assert_eq!(calls(), before);
    drop(full);
    assert_eq!(&fetch_url(request(), &main).unwrap().0.body[..], b"ok");
    assert_eq!(calls(), before + 1);
    assert_eq!(main.test_request_usage(), (0, 0, 0));
    process.shutdown();
}
