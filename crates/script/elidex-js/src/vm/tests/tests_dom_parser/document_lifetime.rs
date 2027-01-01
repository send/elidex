//! HTML §8.5.1 and DOM §4.5. A parsed document belongs to the page VM.
use super::{assert_true, bind_vm, bound_vm};
use elidex_ecs::{DocumentContentType, DocumentKind, Entity};

#[test]
fn dom_parser_records_the_requested_mime_and_kind_independently_of_the_tree() {
    for (mime, kind) in [
        ("text/html", DocumentKind::Html),
        ("text/xml", DocumentKind::Xml),
        ("application/xml", DocumentKind::Xml),
        ("application/xhtml+xml", DocumentKind::Xml),
        ("image/svg+xml", DocumentKind::Xml),
    ] {
        let (mut vm, _session, dom) = bound_vm();
        vm.eval(&format!(
            "globalThis.parsed = new DOMParser().parseFromString('<html></html>', '{mime}')"
        ))
        .unwrap();
        vm.unbind();
        let mut docs = dom.world().query::<(Entity, &DocumentContentType)>();
        let mut parsed = docs.iter().filter(|(node, _)| !dom.is_document_root(*node));
        let (node, content_type) = parsed.next().expect("parsed Document");
        assert_eq!(content_type.0.as_ref(), mime);
        assert_eq!(dom.document_kind(node), Some(kind));
        assert!(parsed.next().is_none());
    }
}

#[test]
fn parsed_owner_survives_collection_and_rebinding_until_teardown() {
    for tail in ["", "</bad>"] {
        for keep_child in [false, true] {
            let (mut vm, mut session, mut dom) = bound_vm();
            assert_true(
                &mut vm,
                &format!(
                    r"
                globalThis.kept = (() => {{
                    const doc = new DOMParser().parseFromString(
                        '<!doctype html><html><head></head><body><template><b></b></template><p>x</p></body></html>{tail}', 'text/html');
                    const child = doc.querySelector('p');
                    child.parentNode.removeChild(child);
                    return {keep_child} ? child : doc;
                }})();
                kept !== document
            "
                ),
            );
            let owner = if keep_child {
                "kept.ownerDocument"
            } else {
                "kept"
            };
            let check = format!(
                r"
                ((doc) => doc !== document && doc.nodeType === 9 &&
                    doc.body.ownerDocument === doc && doc.documentElement.tagName === 'HTML' &&
                    ({keep_child} ? kept.parentNode === null && kept.textContent === 'x' :
                      kept.ownerDocument === null))({owner})
            "
            );
            vm.inner.collect_garbage();
            assert_true(&mut vm, &check);
            let original = vm.eval(owner).unwrap();
            vm.unbind();
            let page = dom.document_root().unwrap();
            let parsed = dom
                .world()
                .query::<(Entity, &DocumentContentType)>()
                .iter()
                .find_map(|(node, mime)| {
                    (node != page
                        && mime.0.as_ref() == "text/html"
                        && !dom.is_inert_template_document(node))
                    .then_some(node)
                })
                .unwrap();
            let wrapper = vm.host_data().unwrap().primary_wrapper(parsed).unwrap();
            assert_eq!(original, super::JsValue::Object(wrapper));
            assert_eq!(dom.document_kind(parsed), Some(DocumentKind::Html));
            vm.inner.collect_garbage();
            // SAFETY: same boxed DOM and session, neither accessed until teardown.
            #[allow(unsafe_code)]
            unsafe {
                bind_vm(&mut vm, &mut session, &mut dom, page);
            }
            vm.inner.collect_garbage();
            assert_true(&mut vm, &check);
            assert_eq!(vm.eval(owner).unwrap(), super::JsValue::Object(wrapper));
            assert_eq!(
                vm.host_data().unwrap().primary_wrapper(parsed),
                Some(wrapper)
            );
            vm.eval("globalThis.kept = null;").unwrap();
            vm.inner.collect_garbage();
            assert_eq!(
                vm.host_data().unwrap().primary_wrapper(parsed),
                Some(wrapper)
            );
            vm.teardown_document();
            assert_eq!(vm.host_data().unwrap().primary_wrapper(parsed), None);
            assert_eq!(dom.document_kind(parsed), Some(DocumentKind::Html));
        }
    }
}
