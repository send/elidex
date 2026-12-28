use super::*;

// Selectors 4 §13.2: comments do not count, the final element does.
#[test]
fn e0_empty_after_comments() {
    let mut dom = EcsDom::new();
    let p = elem(&mut dom, "div");
    for _ in 0..10_000 {
        let child = dom.create_comment_ownerless_fixture("");
        assert!(dom.append_child(p, child));
    }
    let sel = parse_sel(":empty").unwrap();
    assert!(sel.matches(p, &dom));
    let child = elem(&mut dom, "span");
    assert!(dom.append_child(p, child));
    assert!(!sel.matches(p, &dom));
}
