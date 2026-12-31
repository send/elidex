use super::*;

#[test]
fn classic_script_decode_uses_response_element_then_document_encoding() {
    let response = DocumentResponse {
        status: 200,
        url: url::Url::parse("https://example.test/").unwrap(),
        redirected: false,
        headers: vec![(
            "Content-Type".into(),
            "text/html;charset=windows-1252".into(),
        )],
        body: bytes::Bytes::from_static(
            br#"<!doctype html><html><head>
            <script charset="utf-8" src="data:text/javascript;charset=windows-1252,%E9"></script>
            <script charset="shift_jis" src="data:text/javascript;charset=bogus,%82%A0"></script>
            <script charset="bogus" src="data:text/javascript,%E9"></script>
            <script src="data:text/javascript;charset=windows-1252,%EF%BB%BF%C3%A9"></script>
            </head><body></body></html>"#,
        ),
    };
    let origin = SecurityOrigin::from_url(&response.url);
    let mut page = publish_document(
        response.accept(Embedding::TopLevel).unwrap().unwrap(),
        &NetworkHandle::disconnected(),
        SandboxingFlagSet::unsandboxed(),
        &origin,
        crate::AsyncScriptFetch::BeforePublication,
    );
    let scripts = tests::take_scripts(&mut page.dom, page.document);
    assert_eq!(scripts.len(), 4);
    for ((_, script), expected) in scripts.iter().zip(["é", "あ", "é", "é"]) {
        assert!(!script.muted_errors());
        assert_eq!(script.result(), &ScriptResult::External(expected.into()));
    }
}

#[test]
fn classic_script_response_filters_preserve_permissive_and_data_cases() {
    let url = url::Url::parse("https://example.test/").unwrap();
    let handle = NetworkHandle::disconnected();
    let origin = SecurityOrigin::from_url(&url);
    let fetch = |src| {
        resolve_and_fetch_text(
            &url,
            src,
            &handle,
            TextDestination::Script(&ScriptOptions::default(), &origin),
        )
    };
    let style = resolve_and_fetch_text(
        &url,
        "data:text/css;charset=windows-1252,%E9",
        &handle,
        TextDestination::Style(CrossOrigin::Missing, &origin),
    )
    .unwrap();
    assert_eq!(style.text, "�");
    assert!(!style.cors_cross_origin);
    assert_eq!(fetch("data:,ok").unwrap().text, "ok");
    assert_eq!(fetch("data:text/javascript,").unwrap().text, "");
    assert!(fetch("data:image/png,wrong").is_err());
    for (status, mime, nosniff, allowed) in [
        (204, "text/javascript", false, false),
        (205, "text/javascript", false, false),
        (200, "image/png", false, false),
        (200, "audio/mp4", false, false),
        (200, "video/mp4", false, false),
        (200, "text/csv", false, false),
        (200, "text/plain", true, false),
        (200, "text/plain", false, true),
        (200, "", false, true),
        (200, "", true, false),
        (200, "Text/JavaScript; charset=utf-8", true, true),
    ] {
        let mut response =
            elidex_net::data_url::response(&url::Url::parse("data:,ok").unwrap()).unwrap();
        response.status = status;
        response.headers.clear();
        if !mime.is_empty() {
            response.headers.push(("Content-Type".into(), mime.into()));
        }
        if nosniff {
            response
                .headers
                .push(("X-Content-Type-Options".into(), "NoSnIfF, other".into()));
        }
        assert_eq!(
            ScriptOptions::default().decode(&response).is_some(),
            allowed,
            "{status} {mime} {nosniff}"
        );
    }
}

#[test]
fn classic_script_muted_errors() {
    let url = url::Url::parse("https://example.test/").unwrap();
    let origin = SecurityOrigin::from_url(&url);
    for (flags, origin, expected) in [
        (
            SandboxingFlagSet::unsandboxed(),
            origin,
            [false, false, true],
        ),
        (
            elidex_plugin::parse_sandboxing_directive("allow-scripts"),
            SecurityOrigin::opaque(),
            [false, true, true],
        ),
    ] {
        let page = DocumentResponse {
            status: 200, url: url.clone(), redirected: false, headers: vec![],
            body: bytes::Bytes::from_static(br#"<!doctype html><script>0</script><script src="/a"></script><script src="https://other.test/b"></script>"#),
        };
        let handle = NetworkHandle::mock_with_responses(
            ["/a", "https://other.test/b"]
                .into_iter()
                .map(|path| {
                    let at = url.join(path).unwrap();
                    (
                        at.clone(),
                        Ok(elidex_net::Response {
                            status: 200,
                            status_message: std::borrow::Cow::Borrowed(&[]),
                            headers: vec![],
                            body: "42".into(),
                            url: at.clone(),
                            version: elidex_net::HttpVersion::H1,
                            url_list: vec![at],
                            is_redirect_tainted: false,
                            checked_cors: None,
                            encoded_size: None,
                        }),
                    )
                })
                .collect(),
        );
        let mut doc = publish_document(
            page.accept(Embedding::TopLevel).unwrap().unwrap(),
            &handle,
            flags,
            &origin,
            crate::AsyncScriptFetch::BeforePublication,
        );
        assert_eq!(
            tests::take_scripts(&mut doc.dom, doc.document)
                .iter()
                .map(|(_, s)| s.muted_errors())
                .collect::<Vec<_>>(),
            expected
        );
    }
}
