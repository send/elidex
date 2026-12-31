use super::*;
use elidex_ecs::CommentData;
use elidex_script_session::JsObjectRef;

#[test]
fn document_url() {
    let (mut dom, doc, mut session) = setup_document();
    let result = GetDocumentUrl
        .invoke(doc, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::String("about:blank".into()));
}

#[test]
fn a_new_document_starts_complete() {
    let (mut dom, doc, mut session) = setup_document();
    let result = GetReadyState
        .invoke(doc, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::String("complete".into()));
}

#[test]
fn compat_mode() {
    let (mut dom, doc, mut session) = setup_document();
    let result = GetCompatMode
        .invoke(doc, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::String("CSS1Compat".into()));
}

#[test]
fn character_set() {
    let (mut dom, doc, mut session) = setup_document();
    let mut get = |dom: &mut EcsDom| GetCharacterSet.invoke(doc, &[], &mut session, dom);
    assert_eq!(get(&mut dom).unwrap(), JsValue::String("UTF-8".into()));
    let encoding = elidex_ecs::DocumentEncoding::from_label("sjis").unwrap();
    dom.world_mut().insert_one(doc, encoding).unwrap();
    assert_eq!(get(&mut dom).unwrap(), JsValue::String("Shift_JIS".into()));
}

#[test]
fn document_element() {
    let (mut dom, doc, mut session) = setup_document();
    let result = GetDocumentElement
        .invoke(doc, &[], &mut session, &mut dom)
        .unwrap();
    assert!(matches!(result, JsValue::ObjectRef(_)));
}

#[test]
fn document_element_empty() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut session = SessionCore::new();
    let result = GetDocumentElement
        .invoke(doc, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::Null);
}

#[test]
fn document_head() {
    let (mut dom, doc, mut session) = setup_document();
    let result = GetHead.invoke(doc, &[], &mut session, &mut dom).unwrap();
    assert!(matches!(result, JsValue::ObjectRef(_)));
}

#[test]
fn document_head_missing() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut session = SessionCore::new();
    let result = GetHead.invoke(doc, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::Null);
}

#[test]
fn document_body() {
    let (mut dom, doc, mut session) = setup_document();
    let result = GetBody.invoke(doc, &[], &mut session, &mut dom).unwrap();
    assert!(matches!(result, JsValue::ObjectRef(_)));
}

#[test]
fn document_body_missing() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    dom.append_child(doc, html);
    let mut session = SessionCore::new();
    let result = GetBody.invoke(doc, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::Null);
}

#[test]
fn title_get() {
    let (mut dom, doc, mut session) = setup_document();
    let html = find_child_element(&dom, doc, "html").unwrap();
    let head = find_child_element(&dom, html, "head").unwrap();
    let title = dom.create_element_ownerless_fixture("title", Attributes::default());
    let text = dom.create_text_ownerless_fixture("  Hello  World  ");
    dom.append_child(head, title);
    dom.append_child(title, text);

    let result = GetTitle.invoke(doc, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String("Hello World".into()));
}

#[test]
fn title_get_empty() {
    let (mut dom, doc, mut session) = setup_document();
    let result = GetTitle.invoke(doc, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String(String::new().into()));
}

#[test]
fn title_get_preserves_non_ascii_whitespace() {
    // WHATWG HTML §dom-document-title strips and collapses **ASCII**
    // whitespace only (U+0009/A/C/D/20).  NBSP (U+00A0) and the
    // ideographic space (U+3000) are NOT in that set and must be
    // preserved as content.  Rust's `split_whitespace` would collapse
    // them too — pinning the ASCII-only behaviour here.
    let (mut dom, doc, mut session) = setup_document();
    let html = find_child_element(&dom, doc, "html").unwrap();
    let head = find_child_element(&dom, html, "head").unwrap();
    let title = dom.create_element_ownerless_fixture("title", Attributes::default());
    let text = dom.create_text_ownerless_fixture("a\u{00A0}b\u{3000}c");
    dom.append_child(head, title);
    dom.append_child(title, text);

    let result = GetTitle.invoke(doc, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String("a\u{00A0}b\u{3000}c".into()));
}

#[test]
fn title_set() {
    let (mut dom, doc, mut session) = setup_document();

    SetTitle
        .invoke(
            doc,
            &[JsValue::String("New Title".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let result = GetTitle.invoke(doc, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String("New Title".into()));
}

#[test]
fn title_set_creates_element() {
    let (mut dom, doc, mut session) = setup_document();
    SetTitle
        .invoke(
            doc,
            &[JsValue::String("Created".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let html = find_child_element(&dom, doc, "html").unwrap();
    let head = find_child_element(&dom, html, "head").unwrap();
    assert!(find_child_element(&dom, head, "title").is_some());
}

#[test]
fn document_accessors_match_html_tags_case_insensitively() {
    // Pre-arch-hoist-c, the VM-side getters used
    // `EcsDom::first_child_with_tag` which is ASCII case-insensitive
    // (matching HTML element identity rules — TagType stores the
    // raw tag, not the normalized localName).  After migration the
    // handlers must preserve that policy: `<HTML>` / `<HEAD>` /
    // `<BODY>` / `<TITLE>` constructed via
    // `dom.create_element_ownerless_fixture` with upper-case tags must still
    // resolve through
    // `document.{documentElement, head, body, title}` accessors.
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("HTML", Attributes::default());
    let head = dom.create_element_ownerless_fixture("HEAD", Attributes::default());
    let body = dom.create_element_ownerless_fixture("BODY", Attributes::default());
    let title = dom.create_element_ownerless_fixture("TITLE", Attributes::default());
    let title_text = dom.create_text_ownerless_fixture("Mixed Case");
    dom.append_child(doc, html);
    dom.append_child(html, head);
    dom.append_child(html, body);
    dom.append_child(head, title);
    dom.append_child(title, title_text);

    let mut session = SessionCore::new();

    assert!(matches!(
        GetDocumentElement
            .invoke(doc, &[], &mut session, &mut dom)
            .unwrap(),
        JsValue::ObjectRef(_)
    ));
    assert!(matches!(
        GetHead.invoke(doc, &[], &mut session, &mut dom).unwrap(),
        JsValue::ObjectRef(_)
    ));
    assert!(matches!(
        GetBody.invoke(doc, &[], &mut session, &mut dom).unwrap(),
        JsValue::ObjectRef(_)
    ));
    assert_eq!(
        GetTitle.invoke(doc, &[], &mut session, &mut dom).unwrap(),
        JsValue::String("Mixed Case".into())
    );
}

#[test]
fn document_body_accepts_uppercase_frameset() {
    // Same case-insensitive policy for the `<frameset>` branch of
    // GetBody.
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("HTML", Attributes::default());
    let frameset = dom.create_element_ownerless_fixture("FRAMESET", Attributes::default());
    dom.append_child(doc, html);
    dom.append_child(html, frameset);
    let mut session = SessionCore::new();

    assert!(matches!(
        GetBody.invoke(doc, &[], &mut session, &mut dom).unwrap(),
        JsValue::ObjectRef(_)
    ));
}

#[test]
fn title_set_anchors_synthesised_nodes_to_receiver_document() {
    // Build two independent Document entities.  Calling SetTitle
    // on `target_doc` must anchor the synthesised <title> + text-node
    // children to `target_doc`, NOT `other_doc` — directly verifies
    // the handler honours its `this` argument instead of falling
    // back to some hardcoded / first-allocated document.  Pre-fix,
    // `SetTitle` used the ownerless creators (today only the
    // `*_ownerless_fixture` test creators) so the new nodes would
    // inherit the tree-walk fallback rather
    // than the receiver's "node document" (WHATWG DOM §4.4).
    let mut dom = EcsDom::new();

    // Distractor doc that must remain untouched.
    let other_doc = dom.create_document_root();
    let other_html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let other_head = dom.create_element_ownerless_fixture("head", Attributes::default());
    dom.append_child(other_doc, other_html);
    dom.append_child(other_html, other_head);

    // Target doc — receiver of the SetTitle call.
    let target_doc = dom.create_document_root();
    let target_html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let target_head = dom.create_element_ownerless_fixture("head", Attributes::default());
    dom.append_child(target_doc, target_html);
    dom.append_child(target_html, target_head);

    let mut session = SessionCore::new();
    SetTitle
        .invoke(
            target_doc,
            &[JsValue::String("Anchored".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let title = find_child_element(&dom, target_head, "title").expect("title created in target");
    assert_eq!(dom.owner_document(title), Some(target_doc));
    let text = dom.children_iter(title).next().expect("text child");
    assert_eq!(dom.owner_document(text), Some(target_doc));

    // Distractor doc must not have a synthesised title.
    assert!(
        find_child_element(&dom, other_head, "title").is_none(),
        "SetTitle must not touch a non-receiver document"
    );
}

#[test]
fn title_set_replaces_existing() {
    let (mut dom, doc, mut session) = setup_document();
    let html = find_child_element(&dom, doc, "html").unwrap();
    let head = find_child_element(&dom, html, "head").unwrap();
    let title = dom.create_element_ownerless_fixture("title", Attributes::default());
    let text = dom.create_text_ownerless_fixture("Old Title");
    dom.append_child(head, title);
    dom.append_child(title, text);

    SetTitle
        .invoke(
            doc,
            &[JsValue::String("New Title".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let result = GetTitle.invoke(doc, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String("New Title".into()));
}

#[test]
fn create_document_fragment() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut session = SessionCore::new();
    let result = CreateDocumentFragment
        .invoke(doc, &[], &mut session, &mut dom)
        .unwrap();
    assert!(matches!(result, JsValue::ObjectRef(_)));

    if let JsValue::ObjectRef(id) = result {
        let (entity, _) = session
            .identity_map()
            .get(JsObjectRef::from_raw(id))
            .unwrap();
        let nk = dom.world().get::<&NodeKind>(entity).unwrap();
        assert_eq!(*nk, NodeKind::DocumentFragment);
    }
}

#[test]
fn create_comment() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut session = SessionCore::new();
    let result = CreateComment
        .invoke(
            doc,
            &[JsValue::String("test comment".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert!(matches!(result, JsValue::ObjectRef(_)));

    if let JsValue::ObjectRef(id) = result {
        let (entity, _) = session
            .identity_map()
            .get(JsObjectRef::from_raw(id))
            .unwrap();
        let cd = dom.world().get::<&CommentData>(entity).unwrap();
        assert_eq!(cd.0, "test comment");
    }
}

#[test]
fn title_child_text_only() {
    let (mut dom, doc, mut session) = setup_document();
    let html_entity = dom
        .children_iter(doc)
        .find(|e| dom.has_tag(*e, "html"))
        .unwrap();
    let head = dom
        .children_iter(html_entity)
        .find(|e| dom.has_tag(*e, "head"))
        .unwrap();
    let title = dom.create_element_ownerless_fixture("title", Attributes::default());
    dom.append_child(head, title);
    let text = dom.create_text_ownerless_fixture("Hello ");
    dom.append_child(title, text);
    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.append_child(title, span);
    let inner_text = dom.create_text_ownerless_fixture("World");
    dom.append_child(span, inner_text);

    let result = GetTitle.invoke(doc, &[], &mut session, &mut dom).unwrap();
    // Per spec: should only get direct child text, not descendant.
    assert_eq!(result, JsValue::String("Hello".into()));
}

#[test]
fn title_child_text_reads_beyond_ten_thousand_siblings() {
    let mut dom = EcsDom::new();
    let title = dom.create_element_ownerless_fixture("title", Attributes::default());
    for _ in 0..10_000 {
        let comment = dom.create_comment_ownerless_fixture("");
        dom.append_child(title, comment);
    }
    let last = dom.create_text_ownerless_fixture("last");
    dom.append_child(title, last);
    assert_eq!(child_text_content(title, &dom), "last");
}

#[test]
fn title_child_text_excludes_generated_prefix() {
    use elidex_css::{parse_stylesheet, Origin};
    use elidex_ecs::{PseudoElementMarker, TextContent};
    use elidex_plugin::Size;

    let (mut dom, doc, _) = setup_document();
    let html = dom.first_child_with_tag(doc, "html").unwrap();
    let body = dom.first_child_with_tag(html, "body").unwrap();
    let title = dom.create_element_ownerless_fixture("title", Attributes::default());
    dom.append_child(body, title);
    let page = dom.create_text_ownerless_fixture("Page");
    dom.append_child(title, page);
    let css = parse_stylesheet(
        "title { display: block } title::before { content: 'Prefix' }",
        Origin::Author,
    );
    elidex_style::resolve_styles(&mut dom, &[&css], Size::new(800.0, 600.0));

    let prefix = dom.children_iter(title).next().unwrap();
    assert!(dom.world().get::<&PseudoElementMarker>(prefix).is_ok());
    assert_eq!(dom.world().get::<&TextContent>(prefix).unwrap().0, "Prefix");
    assert_eq!(child_text_content(title, &dom), "Page");
}

#[test]
fn body_frameset() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    dom.append_child(doc, html);
    let frameset = dom.create_element_ownerless_fixture("frameset", Attributes::default());
    dom.append_child(html, frameset);
    let mut session = SessionCore::new();

    let result = GetBody.invoke(doc, &[], &mut session, &mut dom).unwrap();
    assert!(matches!(result, JsValue::ObjectRef(_)));
}
