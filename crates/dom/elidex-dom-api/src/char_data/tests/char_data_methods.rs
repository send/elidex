use super::*;
use elidex_ecs::{Attributes, TextContent};
use elidex_script_session::{ComponentKind, DomApiErrorKind};

#[test]
fn whole_text_accumulates_exact_units_across_text_subtypes() {
    use elidex_plugin::DomString;
    let mut dom = EcsDom::new();
    let mut session = SessionCore::new();
    let parent = dom.create_document_fragment_ownerless_fixture();
    let head = dom.create_text_ownerless_fixture(DomString::from_units(vec![0xd800]));
    let tail = dom.create_text_ownerless_fixture(DomString::from_units(vec![0xdc00]));
    dom.world_mut()
        .insert_one(tail, NodeKind::CdataSection)
        .unwrap();
    assert!(dom.append_child(parent, head));
    assert!(dom.append_child(parent, tail));
    assert_eq!(
        GetWholeText
            .invoke(tail, &[], &mut session, &mut dom)
            .unwrap(),
        JsValue::String(DomString::from_units(vec![0xd800, 0xdc00]))
    );
    let barrier = dom.create_comment_ownerless_fixture("");
    assert!(dom.append_child(parent, barrier));
    let isolated = dom.create_text_ownerless_fixture(DomString::from_units(vec![0xd800]));
    assert!(dom.append_child(parent, isolated));
    let mut expected = vec![0xd800];
    let mut last = isolated;
    for _ in 0..128 {
        last = dom.create_text_ownerless_fixture("x");
        assert!(dom.append_child(parent, last));
        expected.push(u16::from(b'x'));
    }
    assert_eq!(
        GetWholeText
            .invoke(last, &[], &mut session, &mut dom)
            .unwrap(),
        JsValue::String(DomString::from_units(expected))
    );
}

#[test]
fn get_data_text() {
    let (mut dom, text, mut session) = setup_text();
    let result = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String("Hello, world!".into()));
}

#[test]
fn get_data_comment() {
    let (mut dom, comment, mut session) = setup_comment();
    let result = GetData
        .invoke(comment, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::String("a comment".into()));
}

#[test]
fn get_data_element_error() {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let mut session = SessionCore::new();
    let result = GetData.invoke(div, &[], &mut session, &mut dom);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().kind, DomApiErrorKind::InvalidStateError);
}

#[test]
fn set_data_text() {
    let (mut dom, text, mut session) = setup_text();
    SetData
        .invoke(
            text,
            &[JsValue::String("new data".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let result = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String("new data".into()));
}

#[test]
fn set_data_comment() {
    let (mut dom, comment, mut session) = setup_comment();
    SetData
        .invoke(
            comment,
            &[JsValue::String("updated".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let result = GetData
        .invoke(comment, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::String("updated".into()));
}

#[test]
fn get_length() {
    let (mut dom, text, mut session) = setup_text();
    let result = GetLength.invoke(text, &[], &mut session, &mut dom).unwrap();
    // "Hello, world!" = 13 UTF-16 code units (all BMP)
    assert_eq!(result, JsValue::Number(13.0));
}

#[test]
fn get_length_utf16_surrogate() {
    let mut dom = EcsDom::new();
    // U+1F44D is 1 Unicode code point but 2 UTF-16 code units
    let text = dom.create_text_ownerless_fixture("A\u{1F44D}B");
    let mut session = SessionCore::new();
    let result = GetLength.invoke(text, &[], &mut session, &mut dom).unwrap();
    // 'A' = 1, thumbs up = 2, 'B' = 1 -> 4 UTF-16 code units
    assert_eq!(result, JsValue::Number(4.0));
}

#[test]
fn substring_data_utf16_surrogate() {
    let mut dom = EcsDom::new();
    let text = dom.create_text_ownerless_fixture("A\u{1F44D}B");
    let mut session = SessionCore::new();
    // substringData(1, 2) should extract the emoji (2 UTF-16 code units)
    let result = SubstringData
        .invoke(
            text,
            &[JsValue::Number(1.0), JsValue::Number(2.0)],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::String("\u{1F44D}".into()));
}

#[test]
fn split_text_utf16_surrogate() {
    let mut dom = EcsDom::new();
    let text = dom.create_text_ownerless_fixture("A\u{1F44D}B");
    let mut session = SessionCore::new();
    // splitText(3) -- after 'A' (1) + emoji (2) = offset 3
    SplitText
        .invoke(text, &[JsValue::Number(3.0)], &mut session, &mut dom)
        .unwrap();
    let head = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(head, JsValue::String("A\u{1F44D}".into()));
}

#[test]
fn split_text_offset_zero() {
    let mut dom = EcsDom::new();
    let text = dom.create_text_ownerless_fixture("hello");
    let mut session = SessionCore::new();
    SplitText
        .invoke(text, &[JsValue::Number(0.0)], &mut session, &mut dom)
        .unwrap();
    let head = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(head, JsValue::String(String::new().into()));
}

#[test]
fn split_text_offset_at_length() {
    let mut dom = EcsDom::new();
    let text = dom.create_text_ownerless_fixture("hello");
    let mut session = SessionCore::new();
    SplitText
        .invoke(text, &[JsValue::Number(5.0)], &mut session, &mut dom)
        .unwrap();
    let head = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(head, JsValue::String("hello".into()));
}

#[test]
fn insert_data_utf16_surrogate() {
    let mut dom = EcsDom::new();
    let text = dom.create_text_ownerless_fixture("A\u{1F44D}B");
    let mut session = SessionCore::new();
    InsertData
        .invoke(
            text,
            &[JsValue::Number(3.0), JsValue::String("X".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let data = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(data, JsValue::String("A\u{1F44D}XB".into()));
}

#[test]
fn delete_data_utf16_surrogate() {
    let mut dom = EcsDom::new();
    let text = dom.create_text_ownerless_fixture("A\u{1F44D}B");
    let mut session = SessionCore::new();
    DeleteData
        .invoke(
            text,
            &[JsValue::Number(1.0), JsValue::Number(2.0)],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let data = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(data, JsValue::String("AB".into()));
}

#[test]
fn replace_data_utf16_surrogate() {
    let mut dom = EcsDom::new();
    let text = dom.create_text_ownerless_fixture("A\u{1F44D}B");
    let mut session = SessionCore::new();
    ReplaceData
        .invoke(
            text,
            &[
                JsValue::Number(1.0),
                JsValue::Number(2.0),
                JsValue::String("XY".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let data = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(data, JsValue::String("AXYB".into()));
}

#[test]
fn insert_data_at_length() {
    let (mut dom, text, mut session) = setup_text();
    InsertData
        .invoke(
            text,
            &[JsValue::Number(13.0), JsValue::String("!".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let data = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(data, JsValue::String("Hello, world!!".into()));
}

#[test]
fn substring_data_valid() {
    let (mut dom, text, mut session) = setup_text();
    let result = SubstringData
        .invoke(
            text,
            &[JsValue::Number(0.0), JsValue::Number(5.0)],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::String("Hello".into()));
}

#[test]
fn substring_data_middle() {
    let (mut dom, text, mut session) = setup_text();
    let result = SubstringData
        .invoke(
            text,
            &[JsValue::Number(7.0), JsValue::Number(5.0)],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::String("world".into()));
}

#[test]
fn substring_data_out_of_bounds() {
    let (mut dom, text, mut session) = setup_text();
    let result = SubstringData.invoke(
        text,
        &[JsValue::Number(100.0), JsValue::Number(5.0)],
        &mut session,
        &mut dom,
    );
    assert!(result.is_err());
}

#[test]
fn substring_data_count_exceeds() {
    let (mut dom, text, mut session) = setup_text();
    let result = SubstringData
        .invoke(
            text,
            &[JsValue::Number(10.0), JsValue::Number(100.0)],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::String("ld!".into()));
}

#[test]
fn append_data() {
    let (mut dom, text, mut session) = setup_text();
    AppendData
        .invoke(
            text,
            &[JsValue::String(" Goodbye!".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let result = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String("Hello, world! Goodbye!".into()));
}

#[test]
fn insert_data_valid() {
    let (mut dom, text, mut session) = setup_text();
    InsertData
        .invoke(
            text,
            &[JsValue::Number(7.0), JsValue::String("beautiful ".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let result = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String("Hello, beautiful world!".into()));
}

#[test]
fn insert_data_at_start() {
    let (mut dom, text, mut session) = setup_text();
    InsertData
        .invoke(
            text,
            &[JsValue::Number(0.0), JsValue::String(">> ".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let result = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String(">> Hello, world!".into()));
}

#[test]
fn insert_data_out_of_bounds() {
    let (mut dom, text, mut session) = setup_text();
    let result = InsertData.invoke(
        text,
        &[JsValue::Number(100.0), JsValue::String("x".into())],
        &mut session,
        &mut dom,
    );
    assert!(result.is_err());
}

#[test]
fn delete_data_valid() {
    let (mut dom, text, mut session) = setup_text();
    DeleteData
        .invoke(
            text,
            &[JsValue::Number(5.0), JsValue::Number(7.0)],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let result = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String("Hello!".into()));
}

#[test]
fn delete_data_count_exceeds() {
    let (mut dom, text, mut session) = setup_text();
    DeleteData
        .invoke(
            text,
            &[JsValue::Number(10.0), JsValue::Number(100.0)],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let result = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String("Hello, wor".into()));
}

#[test]
fn delete_data_out_of_bounds() {
    let (mut dom, text, mut session) = setup_text();
    let result = DeleteData.invoke(
        text,
        &[JsValue::Number(100.0), JsValue::Number(1.0)],
        &mut session,
        &mut dom,
    );
    assert!(result.is_err());
}

#[test]
fn replace_data_valid() {
    let (mut dom, text, mut session) = setup_text();
    ReplaceData
        .invoke(
            text,
            &[
                JsValue::Number(7.0),
                JsValue::Number(5.0),
                JsValue::String("Rust".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let result = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String("Hello, Rust!".into()));
}

#[test]
fn replace_data_out_of_bounds() {
    let (mut dom, text, mut session) = setup_text();
    let result = ReplaceData.invoke(
        text,
        &[
            JsValue::Number(100.0),
            JsValue::Number(1.0),
            JsValue::String("x".into()),
        ],
        &mut session,
        &mut dom,
    );
    assert!(result.is_err());
}

#[test]
fn split_text_handler_returns_tail_and_enqueues_exact_old_units_once() {
    use elidex_script_session::{JsObjectRef, MutationKind};
    for attached in [false, true] {
        let mut dom = EcsDom::new();
        let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
        let original = elidex_plugin::DomString::from_units(vec![0xd800, 65, 0xdc00]);
        let text = dom.create_text_ownerless_fixture(original.clone());
        if attached {
            assert!(dom.append_child(parent, text));
        }
        let mut session = SessionCore::new();
        let JsValue::ObjectRef(id) = SplitText
            .invoke(text, &[JsValue::Number(1.0)], &mut session, &mut dom)
            .unwrap()
        else {
            panic!("splitText must return a Text wrapper");
        };
        let (tail, kind) = session
            .identity_map()
            .get(JsObjectRef::from_raw(id))
            .unwrap();
        assert_eq!(kind, ComponentKind::TextNode);
        assert_ne!(tail, text);
        assert_eq!(dom.get_parent(tail), attached.then_some(parent));
        assert!(dom
            .world()
            .get::<&TextContent>(tail)
            .unwrap()
            .0
            .units()
            .eq([65, 0xdc00]));
        let records = session.take_notify_records();
        assert_eq!(records.len(), 1 + usize::from(attached));
        if attached {
            assert_eq!(records[0].kind, MutationKind::ChildList);
            assert_eq!(records[0].target, parent);
            assert_eq!(records[0].added_nodes, [tail]);
        }
        let change = records.last().unwrap();
        assert_eq!(change.kind, MutationKind::CharacterData);
        assert_eq!(change.target, text);
        assert_eq!(change.old_value.as_ref(), Some(&original));
    }
}

#[test]
fn split_text_valid() {
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    let text = dom.create_text_ownerless_fixture("HelloWorld");
    dom.append_child(parent, text);
    let mut session = SessionCore::new();
    session.get_or_create_wrapper(text, ComponentKind::Element);

    let result = SplitText
        .invoke(text, &[JsValue::Number(5.0)], &mut session, &mut dom)
        .unwrap();
    assert!(matches!(result, JsValue::ObjectRef(_)));

    let orig = GetData.invoke(text, &[], &mut session, &mut dom).unwrap();
    assert_eq!(orig, JsValue::String("Hello".into()));

    let children: Vec<Entity> = dom.children_iter(parent).collect();
    assert_eq!(children.len(), 2);

    let second_data = GetData
        .invoke(children[1], &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(second_data, JsValue::String("World".into()));
}

#[test]
fn split_text_direct_handler_rejects_unnormalized_offsets_before_mutation() {
    for args in [
        vec![],
        vec![JsValue::Undefined],
        vec![JsValue::Number(1.9)],
        vec![JsValue::Number(f64::NAN)],
        vec![JsValue::Number(f64::INFINITY)],
        vec![JsValue::Number(-1.0)],
        vec![JsValue::Number(4_294_967_296.0)],
    ] {
        let mut dom = EcsDom::new();
        let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
        let text = dom.create_text_ownerless_fixture("ab");
        assert!(dom.append_child(parent, text));
        let mut session = SessionCore::new();
        let err = SplitText
            .invoke(text, &args, &mut session, &mut dom)
            .unwrap_err();
        assert_eq!(err.kind, DomApiErrorKind::TypeError);
        assert_eq!(dom.world().get::<&TextContent>(text).unwrap().0, "ab");
        assert_eq!(dom.child_list_uncapped(parent), [text]);
        assert!(session.take_notify_records().is_empty());
    }
}

#[test]
fn split_text_out_of_bounds() {
    let mut dom = EcsDom::new();
    let text = dom.create_text_ownerless_fixture("Hello");
    let mut session = SessionCore::new();
    let result = SplitText.invoke(text, &[JsValue::Number(100.0)], &mut session, &mut dom);
    assert!(result.is_err());
}

#[test]
fn split_text_inserts_after() {
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    let text1 = dom.create_text_ownerless_fixture("AB");
    let text2 = dom.create_text_ownerless_fixture("CD");
    dom.append_child(parent, text1);
    dom.append_child(parent, text2);
    let mut session = SessionCore::new();

    SplitText
        .invoke(text1, &[JsValue::Number(1.0)], &mut session, &mut dom)
        .unwrap();

    let children: Vec<Entity> = dom.children_iter(parent).collect();
    assert_eq!(children.len(), 3);
    let d0 = GetData
        .invoke(children[0], &[], &mut session, &mut dom)
        .unwrap();
    let d1 = GetData
        .invoke(children[1], &[], &mut session, &mut dom)
        .unwrap();
    let d2 = GetData
        .invoke(children[2], &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(d0, JsValue::String("A".into()));
    assert_eq!(d1, JsValue::String("B".into()));
    assert_eq!(d2, JsValue::String("CD".into()));
}

#[test]
fn split_text_on_element_error() {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let mut session = SessionCore::new();
    let result = SplitText.invoke(div, &[JsValue::Number(0.0)], &mut session, &mut dom);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().kind, DomApiErrorKind::InvalidStateError);
}

// -----------------------------------------------------------------------
// Step 4 tests: rev_version, IndexSizeError, validation, spec fixes
// -----------------------------------------------------------------------

#[test]
fn set_data_rev_version() {
    let (mut dom, text, mut session) = setup_text();
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(parent, text);
    let v1 = dom.inclusive_descendants_version(text);
    SetData
        .invoke(
            text,
            &[JsValue::String("new".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let v2 = dom.inclusive_descendants_version(text);
    assert_ne!(v1, v2);
}

#[test]
fn append_data_rev_version() {
    let (mut dom, text, mut session) = setup_text();
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(parent, text);
    let v1 = dom.inclusive_descendants_version(text);
    AppendData
        .invoke(
            text,
            &[JsValue::String(" extra".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let v2 = dom.inclusive_descendants_version(text);
    assert_ne!(v1, v2);
}

#[test]
fn index_size_error_kind() {
    let (mut dom, text, mut session) = setup_text();
    let err = SubstringData
        .invoke(
            text,
            &[JsValue::Number(999.0), JsValue::Number(1.0)],
            &mut session,
            &mut dom,
        )
        .unwrap_err();
    assert_eq!(err.kind, DomApiErrorKind::IndexSizeError);
}

#[test]
fn split_text_still_works() {
    let (mut dom, text, mut session) = setup_text();
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(parent, text);
    session.get_or_create_wrapper(text, ComponentKind::Element);

    let result = SplitText
        .invoke(text, &[JsValue::Number(5.0)], &mut session, &mut dom)
        .unwrap();
    assert!(matches!(result, JsValue::ObjectRef(_)));
    let tc = dom.world().get::<&TextContent>(text).unwrap();
    assert_eq!(tc.0, "Hello");
}

#[test]
fn character_data_nodes_splice_and_slice_individual_units() {
    use elidex_plugin::DomString;

    let mut dom = EcsDom::new();
    let mut session = SessionCore::new();
    let text = dom.create_text_ownerless_fixture("");
    let comment = dom.create_comment_ownerless_fixture("");
    let cdata = dom.create_text_ownerless_fixture("");
    dom.world_mut()
        .insert_one(cdata, elidex_ecs::NodeKind::CdataSection)
        .unwrap();
    let string = |units: &[u16]| JsValue::String(DomString::from_units(units.to_vec()));
    for node in [text, comment, cdata] {
        SetData
            .invoke(
                node,
                &[string(&[0xd800, 65, 0xdc00])],
                &mut session,
                &mut dom,
            )
            .unwrap();
        DeleteData
            .invoke(
                node,
                &[JsValue::Number(1.0), JsValue::Number(1.0)],
                &mut session,
                &mut dom,
            )
            .unwrap();
        for (offset, expected) in [(0.0, vec![0xd800]), (1.0, vec![0xdc00]), (2.0, vec![])] {
            let result = SubstringData
                .invoke(
                    node,
                    &[JsValue::Number(offset), JsValue::Number(1.0)],
                    &mut session,
                    &mut dom,
                )
                .unwrap();
            assert_eq!(result, string(&expected));
        }
        InsertData
            .invoke(
                node,
                &[JsValue::Number(1.0), string(&[66])],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert_eq!(
            GetData.invoke(node, &[], &mut session, &mut dom).unwrap(),
            string(&[0xd800, 66, 0xdc00])
        );
    }
}

#[test]
fn split_text_inside_surrogate_pair_preserves_both_payloads() {
    let mut dom = EcsDom::new();
    let node = dom.create_text_ownerless_fixture("😀");
    let (tail, _) = crate::char_data::split_text::split_text_at_offset(node, 1, &mut dom).unwrap();
    for (entity, unit) in [(node, 0xd83d), (tail, 0xde00)] {
        assert_eq!(
            dom.world()
                .get::<&elidex_ecs::TextContent>(entity)
                .unwrap()
                .0
                .units()
                .collect::<Vec<_>>(),
            [unit]
        );
    }
}
