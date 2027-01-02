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
    let html = dom.first_child_with_tag(doc, "html").unwrap();
    let head = dom.first_child_with_tag(html, "head").unwrap();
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
    let html = dom.first_child_with_tag(doc, "html").unwrap();
    let head = dom.first_child_with_tag(html, "head").unwrap();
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

    let html = dom.first_child_with_tag(doc, "html").unwrap();
    let head = dom.first_child_with_tag(html, "head").unwrap();
    assert!(dom.first_child_with_tag(head, "title").is_some());
}

#[test]
fn document_accessors_require_exact_html_names() {
    use elidex_ecs::{Namespace, NewNodeOwner};
    for (ns, names) in [
        (Namespace::Html, ["HEAD", "BODY", "FRAMESET", "TITLE"]),
        (Namespace::Svg, ["head", "body", "frameset", "title"]),
        (Namespace::MathMl, ["head", "body", "frameset", "title"]),
    ] {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let html = dom.create_element_ownerless_fixture("html", Attributes::default());
        assert!(dom.append_child(doc, html));
        let [head, body, frameset, title] = names.map(|name| {
            let child = dom.create_element_ns(
                name,
                ns,
                Attributes::default(),
                NewNodeOwner::ownerless_fixture(),
            );
            assert_eq!(dom.namespace_of(child).uri(), ns.uri());
            child
        });
        for child in [head, frameset, body] {
            assert!(dom.append_child(html, child));
        }
        let mut session = SessionCore::new();
        assert_eq!(
            GetHead.invoke(doc, &[], &mut session, &mut dom).unwrap(),
            JsValue::Null
        );
        assert_eq!(
            GetBody.invoke(doc, &[], &mut session, &mut dom).unwrap(),
            JsValue::Null
        );
        let real_head = dom.create_element_ownerless_fixture("head", Attributes::default());
        assert!(dom.append_child(html, real_head));
        assert!(dom.append_child(real_head, title));
        let text = dom.create_text_ownerless_fixture("foreign");
        assert!(dom.append_child(title, text));
        assert_eq!(
            GetTitle.invoke(doc, &[], &mut session, &mut dom).unwrap(),
            JsValue::String("".into())
        );
        SetTitle
            .invoke(
                doc,
                &[JsValue::String("new".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert_eq!(dom.get_first_child(title), Some(text));
        assert_eq!(
            GetTitle.invoke(doc, &[], &mut session, &mut dom).unwrap(),
            JsValue::String("new".into())
        );
    }
}

#[test]
fn document_element_need_not_be_the_html_root() {
    use elidex_ecs::{Namespace, NewNodeOwner};
    for (ns, name) in [(Namespace::Html, "HTML"), (Namespace::Svg, "html")] {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let root = dom.create_element_ns(
            name,
            ns,
            Attributes::default(),
            NewNodeOwner::ownerless_fixture(),
        );
        assert!(dom.append_child(doc, root));
        assert_eq!(dom.namespace_of(root).uri(), ns.uri());
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        assert!(dom.append_child(root, body));
        let mut session = SessionCore::new();
        assert!(matches!(
            GetDocumentElement
                .invoke(doc, &[], &mut session, &mut dom)
                .unwrap(),
            JsValue::ObjectRef(_)
        ));
        assert_eq!(
            GetBody.invoke(doc, &[], &mut session, &mut dom).unwrap(),
            JsValue::Null
        );
    }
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

    let title = dom
        .first_child_with_tag(target_head, "title")
        .expect("title created in target");
    assert_eq!(dom.owner_document(title), Some(target_doc));
    let text = dom.children_iter(title).next().expect("text child");
    assert_eq!(dom.owner_document(text), Some(target_doc));

    // Distractor doc must not have a synthesised title.
    assert!(
        dom.first_child_with_tag(other_head, "title").is_none(),
        "SetTitle must not touch a non-receiver document"
    );
}

#[test]
fn title_set_replaces_existing() {
    let (mut dom, doc, mut session) = setup_document();
    let html = dom.first_child_with_tag(doc, "html").unwrap();
    let head = dom.first_child_with_tag(html, "head").unwrap();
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
        .find(|e| dom.matches_element_name(*e, elidex_ecs::ElementNameQuery::Html("html")))
        .unwrap();
    let head = dom
        .children_iter(html_entity)
        .find(|e| dom.matches_element_name(*e, elidex_ecs::ElementNameQuery::Html("head")))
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

#[test]
fn title_in_body_is_reused_and_a_foreign_root_prevents_writes() {
    use elidex_ecs::{Namespace, NewNodeOwner};
    for ns in [Namespace::Html, Namespace::MathMl] {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let root = dom.create_element_ns(
            "html",
            ns,
            Attributes::default(),
            NewNodeOwner::ownerless_fixture(),
        );
        assert!(dom.append_child(doc, root));
        let [head, body, title] = ["head", "body", "title"]
            .map(|name| dom.create_element_ownerless_fixture(name, Attributes::default()));
        assert!(dom.append_child(root, head));
        assert!(dom.append_child(root, body));
        assert!(dom.append_child(body, title));
        let mut session = SessionCore::new();
        let text = dom.create_text_with_owner("old", NewNodeOwner::ownerless_fixture());
        assert!(dom.append_child(title, text));
        assert_eq!(
            GetTitle.invoke(doc, &[], &mut session, &mut dom).unwrap(),
            JsValue::String("old".into())
        );
        SetTitle
            .invoke(
                doc,
                &[JsValue::String("new".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        let expected = if ns == Namespace::Html { "new" } else { "old" };
        assert_eq!(
            GetTitle.invoke(doc, &[], &mut session, &mut dom).unwrap(),
            JsValue::String(expected.into())
        );
        assert!(dom.get_first_child(head).is_none());
    }
}

#[test]
fn svg_title_is_a_direct_child_and_is_created_first() {
    use elidex_ecs::{Namespace, NewNodeOwner};
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let [svg, g, nested] = ["svg", "g", "title"].map(|name| {
        dom.create_element_ns(
            name,
            Namespace::Svg,
            Attributes::default(),
            NewNodeOwner::ownerless_fixture(),
        )
    });
    assert!(dom.append_child(doc, svg));
    assert!(dom.append_child(svg, g));
    assert!(dom.append_child(g, nested));
    let mut session = SessionCore::new();
    for value in ["first", "second"] {
        SetTitle
            .invoke(
                doc,
                &[JsValue::String(value.into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        let title = dom.get_first_child(svg).unwrap();
        assert_eq!(dom.namespace_of(title), Namespace::Svg);
        assert_eq!(dom.children_iter(svg).collect::<Vec<_>>(), [title, g]);
        assert_eq!(
            GetTitle.invoke(doc, &[], &mut session, &mut dom).unwrap(),
            JsValue::String(value.into())
        );
    }
}
