//! The marks of the elements that the parser created before the `<base>` element of the
//! document.

use elidex_ecs::{CreatedBeforeBase, Entity};

use crate::{parse_html, parse_strict, ParseResult};

/// The `id` of each marked element in shadow-including tree order.
fn marked(parsed: &ParseResult) -> Vec<String> {
    let dom = &parsed.dom;
    let is_marked = |node: Entity| dom.world().get::<&CreatedBeforeBase>(node).is_ok();
    let mut ids = Vec::new();
    dom.for_each_shadow_inclusive_descendant(parsed.document, &mut |node| {
        if let Some(id) = dom.get_attribute(node, "id").filter(|_| is_marked(node)) {
            ids.push(id.to_scalar().into_owned());
        }
    });
    ids
}

/// `head` in a conforming document with an `i` in its body, parsed by both backends.
fn both(head: &str) -> [ParseResult; 2] {
    let html =
        format!("<!DOCTYPE html><html><head>{head}</head><body><i id=body></i></body></html>");
    [
        parse_strict(crate::ParseDocumentOptions::PAGE, &html).expect("conforming"),
        parse_html(crate::ParseDocumentOptions::PAGE, &html),
    ]
}

#[test]
fn both_backends_mark_the_elements_before_the_first_base_with_an_href() {
    for (head, expected) in [
        ("<link id=a><base href=b/><link id=c>", vec!["a"]),
        (
            "<link id=a><base target=_top><link id=b><base href=b/><base href=c/><link id=c>",
            vec!["a", "b"],
        ),
        ("<base href=b/><link id=a>", vec![]),
        ("<link id=a>", vec![]),
        ("<link id=a><base target=_top>", vec![]),
        ("<link id=a><template><base href=b/></template>", vec![]),
    ] {
        for parsed in both(head) {
            assert_eq!(marked(&parsed), expected, "{head} {:?}", parsed.tier);
        }
    }
}

#[test]
fn an_element_in_a_shadow_tree_is_marked_by_its_own_creation() {
    let shadow =
        |id| format!("<div><template shadowrootmode=open><i id={id}></i></template></div>");
    let html = format!(
        "<!DOCTYPE html><html><head></head><body>{}<base href=b/>{}</body></html>",
        shadow("a"),
        shadow("b")
    );
    for parsed in [
        parse_strict(crate::ParseDocumentOptions::PAGE, &html).expect("conforming"),
        parse_html(crate::ParseDocumentOptions::PAGE, &html),
    ] {
        assert_eq!(marked(&parsed), ["a"], "{:?}", parsed.tier);
    }
}

/// The order of creation counts, not the order of the finished tree.
#[test]
fn the_order_of_creation_decides() {
    let parsed = parse_html(
        crate::ParseDocumentOptions::PAGE,
        "<table><tr><td><img id=a></td></tr><div><base href=b/></div><tr><td><img id=b></table>",
    );
    assert_eq!(marked(&parsed), ["a"]);
}

/// No element takes the value of a `<base>` that came after it.
#[test]
fn the_base_is_the_one_that_counts_after_the_parse() {
    let parsed = parse_html(crate::ParseDocumentOptions::PAGE,
        "<table><tr><td><base href=b/><img id=a></td></tr><div><base href=c/></div><tr><td><img id=b></table>",
    );
    assert_eq!(marked(&parsed), ["a"]);
}

#[test]
fn a_clone_is_not_marked() {
    let mut parsed = parse_html(
        crate::ParseDocumentOptions::PAGE,
        "<i id=a></i><base href=b/>",
    );
    assert_eq!(marked(&parsed), ["a"]);
    let dom = &mut parsed.dom;
    let source = dom.find_by_id(parsed.document, "a").unwrap();
    let owner = dom.node_document_for_new_nodes(parsed.document);
    let clone = dom.clone_node_shallow(source, owner).unwrap();
    assert!(dom.world().get::<&CreatedBeforeBase>(clone).is_err());
}
