use super::*;
use elidex_ecs::{Namespace, NewNodeOwner, ShadowRootMode};

const ENDPOINTS: [&str; 3] = [":first-of-type", ":last-of-type", ":only-of-type"];
const ONLY: [bool; 3] = [true, true, true];
const FIRST: [bool; 3] = [true, false, false];
const LAST: [bool; 3] = [false, true, false];
const NEITHER: [bool; 3] = [false; 3];

fn endpoints() -> [Selector; 3] {
    let parsed = ENDPOINTS.map(parse_selector_from_str);
    assert_eq!(
        parsed.each_ref().map(Result::is_ok),
        [true; 3],
        "{ENDPOINTS:?}"
    );
    parsed.map(|list| list.unwrap().remove(0))
}

fn check(dom: &EcsDom, selectors: &[Selector; 3], cases: &[(Entity, [bool; 3])]) {
    let positions = [
        ":nth-of-type(1)",
        ":nth-last-of-type(1)",
        ":nth-of-type(1):nth-last-of-type(1)",
    ]
    .map(|css| parse_selector_from_str(css).unwrap().remove(0));
    let seconds = [":nth-of-type(2)", ":nth-last-of-type(2)"]
        .map(|css| parse_selector_from_str(css).unwrap().remove(0));
    let child_pairs = [
        (":first-child", ":nth-child(1)"),
        (":last-child", ":nth-last-child(1)"),
        (":only-child", ":nth-child(1):nth-last-child(1)"),
    ]
    .map(|(endpoint, position)| {
        (
            parse_list(endpoint).unwrap().remove(0),
            parse_list(position).unwrap().remove(0),
        )
    });
    for &(node, expected) in cases {
        for (endpoint, position) in &child_pairs {
            assert_eq!(
                endpoint.matches(node, dom),
                position.matches(node, dom),
                "{node:?} {position:?}"
            );
        }
        let actual = selectors.each_ref().map(|s| s.matches(node, dom));
        assert_eq!(actual, expected, "{node:?} {ENDPOINTS:?}");
        assert_eq!(
            positions.each_ref().map(|s| s.matches(node, dom)),
            expected,
            "{node:?}"
        );
        if expected == ONLY {
            assert!(seconds.iter().all(|s| !s.matches(node, dom)));
        }
    }
}

#[test]
#[allow(clippy::many_single_char_names)] // Entity labels follow the plan's move table.
fn typed_endpoints_follow_moves_and_detachment() {
    let selectors = endpoints();
    let first = parse_sel(":first-child").unwrap();
    let mut dom = EcsDom::new();
    let [p, q, a, b, c, d] =
        ["div", "div", "span", "em", "span", "span"].map(|tag| elem(&mut dom, tag));
    let text = dom.create_text_ownerless_fixture("text");
    let comment = dom.create_comment_ownerless_fixture("c");
    check(
        &dom,
        &selectors,
        &[(a, ONLY), (text, NEITHER), (comment, NEITHER)],
    );
    assert!(dom.append_child(q, d));
    for node in [a, text, b, comment, c] {
        assert!(dom.append_child(p, node));
    }
    check(&dom, &selectors, &[(text, NEITHER), (comment, NEITHER)]);
    let original = [(a, FIRST), (b, ONLY), (c, LAST), (d, ONLY)];
    check(&dom, &selectors, &original);
    assert_eq!(
        [a, b, c].map(|e| first.matches(e, &dom)),
        [true, false, false]
    );
    assert!(dom.remove_child(p, a));
    check(&dom, &selectors, &[(a, ONLY), (b, ONLY), (c, ONLY)]);
    assert!(first.matches(b, &dom));
    assert!(dom.append_child(p, a));
    check(&dom, &selectors, &[(c, FIRST), (a, LAST), (b, ONLY)]);
    assert!(dom.insert_before(q, a, d));
    check(&dom, &selectors, &[(c, ONLY), (a, FIRST), (d, LAST)]);
    assert!(dom.insert_before(p, a, b));
    check(&dom, &selectors, &original);
    assert!(dom.append_child(p, d));
    check(
        &dom,
        &selectors,
        &[(a, FIRST), (c, NEITHER), (d, LAST), (b, ONLY)],
    );
}

#[test]
fn typed_endpoints_use_physical_siblings_across_tree_scopes() {
    let selectors = endpoints();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = elem(&mut dom, "html");
    let before = dom.create_comment_ownerless_fixture("before");
    let after = dom.create_comment_ownerless_fixture("after");
    for node in [before, html, after] {
        assert!(dom.append_child(doc, node));
    }
    check(&dom, &selectors, &[(html, ONLY)]);
    let host = elem(&mut dom, "div");
    let light = elem(&mut dom, "span");
    let other = elem(&mut dom, "span");
    assert!(dom.append_child(host, light));
    assert!(dom.append_child(host, other));
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let fragment = dom.create_document_fragment_ownerless_fixture();
    for parent in [fragment, root] {
        let [a, b, c] = ["span", "em", "span"].map(|tag| elem(&mut dom, tag));
        let text = dom.create_text_ownerless_fixture(" ");
        let comment = dom.create_comment_ownerless_fixture("c");
        for node in [text, a, b, comment, c] {
            assert!(dom.append_child(parent, node));
        }
        check(&dom, &selectors, &[(a, FIRST), (b, ONLY), (c, LAST)]);
    }
    let slot = elem(&mut dom, "slot");
    let named = elem_with_attr(&mut dom, "slot", "name", "x");
    assert!(dom.append_child(root, slot));
    assert!(dom.append_child(root, named));
    assert_eq!(dom.assigned_nodes(slot, false), [light, other]);
    check(&dom, &selectors, &[(light, FIRST), (other, LAST)]);
    let _ = dom.set_attribute(light, "slot", "x");
    assert_eq!(dom.assigned_nodes(named, false), [light]);
    assert_eq!(dom.assigned_nodes(slot, false), [other]);
    check(&dom, &selectors, &[(light, FIRST), (other, LAST)]);
}

#[test]
fn typed_endpoints_compare_namespace_and_exact_local_name() {
    let selectors = endpoints();
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let [html, svg, math, html2, camel, lower, path, path2] = [
        ("a", Namespace::Html),
        ("a", Namespace::Svg),
        ("a", Namespace::MathMl),
        ("a", Namespace::Html),
        ("linearGradient", Namespace::Svg),
        ("lineargradient", Namespace::Svg),
        ("path", Namespace::Svg),
        ("path", Namespace::Svg),
    ]
    .map(|(tag, ns)| {
        dom.create_element_ns(
            tag,
            ns,
            Attributes::default(),
            NewNodeOwner::ownerless_fixture(),
        )
    });
    for node in [html, svg, math, html2, camel, lower, path, path2] {
        assert!(dom.append_child(parent, node));
    }
    check(
        &dom,
        &selectors,
        &[
            (html, FIRST),
            (svg, ONLY),
            (math, ONLY),
            (html2, LAST),
            (camel, ONLY),
            (lower, ONLY),
            (path, FIRST),
            (path2, LAST),
        ],
    );
}

#[test]
fn typed_endpoints_ignore_ancestors_and_siblings_descendants() {
    let selectors = endpoints();
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let target = elem(&mut dom, "div");
    for node in [elem(&mut dom, "section"), target, elem(&mut dom, "aside")] {
        let child = elem(&mut dom, "div");
        assert!(dom.append_child(node, child));
        assert!(dom.append_child(parent, node));
        check(&dom, &selectors, &[(child, ONLY)]);
    }
    check(&dom, &selectors, &[(target, ONLY)]);
    let container = elem(&mut dom, "section");
    for node in [elem(&mut dom, "div"), parent, elem(&mut dom, "div")] {
        assert!(dom.append_child(container, node));
    }
    check(&dom, &selectors, &[(target, ONLY), (parent, NEITHER)]);
}

#[test]
fn typed_endpoints_specificity() {
    for name in ENDPOINTS {
        for text in [name.to_owned(), name.to_ascii_uppercase()] {
            assert_eq!(
                parse_selector_from_str(&text).unwrap()[0].specificity,
                spec(0, 1, 0)
            );
        }
        assert!(parse_selector_from_str(&format!("{name}()")).is_err());
    }
    assert_eq!(
        parse_sel("span:only-of-type").unwrap().specificity,
        spec(0, 1, 1)
    );
}

#[test]
fn typed_endpoints_stop_at_first_peer_in_each_direction() {
    use super::super::traverse::is_type_endpoint;

    fn scan(
        dom: &EcsDom,
        start: Entity,
        step: fn(&EcsDom, Entity) -> Option<Entity>,
    ) -> (bool, usize) {
        let mut visits = 0;
        let endpoint = is_type_endpoint(dom, start, |dom, node| {
            let next = step(dom, node);
            visits += usize::from(next.is_some());
            next
        });
        (endpoint, visits)
    }

    const GAP: usize = 10_001;
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let [first, left, right, last] = std::array::from_fn(|_| elem(&mut dom, "span"));
    assert!(dom.append_child(parent, first));
    assert!(dom.append_child(parent, left));
    for _ in 0..GAP {
        let other = elem(&mut dom, "em");
        assert!(dom.append_child(parent, other));
    }
    assert!(dom.append_child(parent, right));
    assert!(dom.append_child(parent, last));
    let prev = EcsDom::prev_element_sibling;
    let next = EcsDom::next_element_sibling;
    assert_eq!(scan(&dom, left, prev), (false, 1));
    assert_eq!(scan(&dom, right, next), (false, 1));
    assert_eq!(scan(&dom, left, next), (false, GAP + 1));
    assert_eq!(scan(&dom, right, prev), (false, GAP + 1));
    assert!(dom.remove_child(parent, first));
    assert!(dom.remove_child(parent, last));
    assert!(dom.remove_child(parent, right));
    assert_eq!(scan(&dom, left, next), (true, GAP));
    assert!(dom.append_child(parent, left));
    assert_eq!(scan(&dom, left, prev), (true, GAP));
}
