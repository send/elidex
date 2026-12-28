use super::test_support::{activate, compat, elem, entry, install, page, raw};
use elidex_ecs::EcsDom;

#[test]
fn h2_first_handler_is_processed_on_insertion() {
    let mut dom = EcsDom::new();
    let (doc, body) = page(&mut dom);
    let active = activate(&mut dom, doc);
    let p = elem(&mut dom, "p", &[]);
    let button = elem(&mut dom, "button", &[("onclick", "go()")]);
    assert!(dom.append_child(p, button));
    for _ in 0..10_001 {
        let child = dom.create_comment_ownerless_fixture("");
        assert!(dom.append_child(p, child));
    }
    install(&mut dom, compat(), Some(active));
    assert!(dom.append_child(body, p));
    assert_eq!(entry(&dom, button, "click"), raw("go()"));
}
