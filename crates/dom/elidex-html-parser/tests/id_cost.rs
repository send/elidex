//! Run with cargo test --release -p elidex-html-parser --test id_cost -- --ignored --nocapture.
//! Compare identical runs on the same machine. Keep setup, checks and drop outside each interval.
use elidex_ecs::{Attributes, EcsDom, Entity, NewNodeOwner};
use elidex_html_parser::{parse_html, parse_strict, ParseDocumentOptions};
use std::fmt::Write;
use std::hint::black_box;
use std::time::Instant;

fn samples(mut sample: impl FnMut() -> u128) -> [u128; 11] {
    sample();
    let mut times = [0; 11];
    times.fill_with(&mut sample);
    times
}

fn timed<T>(run: impl FnOnce() -> T) -> (u128, T) {
    let start = Instant::now();
    let result = black_box(run());
    (start.elapsed().as_nanos(), result)
}

fn tree(ids: &[Option<String>], deep: bool) -> (EcsDom, Entity, Entity) {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut root = dom.create_element_ownerless_fixture("section", Attributes::default());
    for id in ids {
        let mut attrs = Attributes::default();
        if let Some(value) = id {
            attrs.set("id", value.as_str());
        }
        let node = dom.create_element_ownerless_fixture("div", attrs);
        if deep {
            assert!(dom.append_child(node, root));
            root = node;
        } else {
            assert!(dom.append_child(root, node));
        }
    }
    assert!(dom.append_child(doc, root));
    (dom, doc, root)
}

fn measure(kind: &str, ids: &[Option<String>]) {
    let n = ids.len();
    let mut html = String::from("<!doctype html><html><head><title>x</title></head><body>");
    for id in ids {
        if let Some(value) = id {
            write!(html, "<div id=\"{value}\"></div>").unwrap();
        } else {
            html.push_str("<div></div>");
        }
    }
    html.push_str("</body></html>");
    for strict in [true, false] {
        let ns = samples(|| {
            let (elapsed, parsed) = timed(|| {
                if strict {
                    parse_strict(ParseDocumentOptions::PAGE, html.as_str()).unwrap()
                } else {
                    parse_html(ParseDocumentOptions::PAGE, &html)
                }
            });
            assert!(parsed.dom.contains(parsed.document));
            elapsed
        });
        println!("{kind} {n} parse strict={strict} {ns:?} ns");
    }
    for deep in [false, true] {
        let ns = samples(|| {
            let (mut dom, _, root) = tree(ids, deep);
            let mut pairs = Vec::new();
            let (elapsed, copy) =
                timed(|| dom.clone_subtree(root, &mut pairs, NewNodeOwner::ownerless_fixture()));
            assert!(copy.is_some());
            assert_eq!(pairs.len(), n + 1);
            elapsed
        });
        println!("{kind} {n} clone deep={deep} {ns:?} ns");
    }
    let moved = samples(|| {
        let (mut dom, _, root) = tree(ids, false);
        let dest = dom.create_document_fragment_ownerless_fixture();
        let (elapsed, ok) = timed(|| dom.append_child(dest, root));
        assert!(ok);
        assert_eq!(dom.get_parent(root), Some(dest));
        elapsed
    });
    let removed = samples(|| {
        let (mut dom, _, root) = tree(ids, false);
        let (elapsed, ok) = timed(|| dom.despawn_subtree(root));
        assert!(ok);
        assert!(!dom.contains(root));
        elapsed
    });
    println!("{kind} {n} move {moved:?} ns destroy {removed:?} ns");
    let (dom, doc, _) = tree(ids, false);
    let key = ids[n - 1].as_deref().unwrap_or("missing");
    let read = samples(|| {
        timed(|| {
            for _ in 0..100 {
                black_box(dom.find_by_id(doc, black_box(key)));
            }
        })
        .0
    });
    assert_eq!(dom.find_by_id(doc, key).is_some(), ids[n - 1].is_some());
    println!("{kind} {n} lookup x100 {read:?} ns");
}

#[test]
#[ignore = "manual release timing comparison"]
fn id_cost() {
    for n in [1000, 2000] {
        measure("absent", &vec![None; n]);
        measure(
            "unique",
            &(0..n).map(|i| Some(format!("k{i}"))).collect::<Vec<_>>(),
        );
        measure("duplicate", &vec![Some("same".to_owned()); n]);
    }
}

#[test]
fn lookup_immediately_after_parsing() {
    let html = r#"<!doctype html><html><head><title>x</title></head><body><div><i id="a"></i></div><b id="a"></b><p id="b"></p></body></html>"#;
    for parsed in [
        parse_strict(ParseDocumentOptions::PAGE, html).unwrap(),
        parse_html(ParseDocumentOptions::PAGE, html),
    ] {
        let dom = &parsed.dom;
        let mut nodes = Vec::new();
        let mut cursor = dom.get_first_child(parsed.document);
        let mut pending = Vec::new();
        while let Some(node) = cursor {
            nodes.push(node);
            pending.extend(dom.get_next_sibling(node));
            cursor = dom.get_first_child(node).or_else(|| pending.pop());
        }
        for (key, count) in [("a", 2), ("b", 1), ("missing", 0)] {
            let matches: Vec<_> = nodes
                .iter()
                .copied()
                .filter(|&node| {
                    dom.get_attribute(node, "id")
                        .as_ref()
                        .is_some_and(|value| value == key)
                })
                .collect();
            assert_eq!(matches.len(), count);
            assert_eq!(
                dom.find_by_id(parsed.document, key),
                matches.first().copied()
            );
        }
    }
}
