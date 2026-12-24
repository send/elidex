//! `has_listener_on_path` over the DOM §2.9 event path.

use super::test_support::*;
use super::*;
use elidex_ecs::ShadowRootMode;

struct Tree {
    dom: EcsDom,
    active: ActiveDocument,
    body: Entity,
    target: Entity,
    other: Entity,
}

fn tree() -> Tree {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let window = dom.create_window_root();
    let html = elem(&mut dom, "html");
    let body = elem(&mut dom, "body");
    let target = elem(&mut dom, "p");
    let other = elem(&mut dom, "p");
    assert!(dom.append_child(document, html));
    assert!(dom.append_child(html, body));
    assert!(dom.append_child(body, target));
    assert!(dom.append_child(body, other));
    Tree {
        dom,
        active: ActiveDocument { document, window },
        body,
        target,
        other,
    }
}

fn heard(t: &Tree, target: Entity) -> bool {
    let event = DispatchEvent::new_composed("keydown", target);
    has_listener_on_path(&t.dom, &event, Some(t.active))
}

#[test]
fn a_listener_of_either_phase_on_the_path_counts() {
    for capture in [false, true] {
        for place in 0..4 {
            let mut t = tree();
            let entity = [t.target, t.body, t.active.document, t.active.window][place];
            add_listener(&mut t.dom, entity, "keydown", capture);
            assert!(heard(&t, t.target), "capture={capture} place={place}");
        }
    }
}

#[test]
fn another_type_another_branch_or_no_listener_does_not_count() {
    let mut t = tree();
    assert!(!heard(&t, t.target));
    add_listener(&mut t.dom, t.body, "keyup", false);
    add_listener(&mut t.dom, t.other, "keydown", false);
    assert!(!heard(&t, t.target));
}

#[test]
fn an_event_handler_entry_counts() {
    // The entry that an `onkeydown` content attribute or IDL attribute makes.
    let mut t = tree();
    let mut listeners = EventListeners::new();
    listeners.add_event_handler("keydown");
    t.dom.world_mut().insert_one(t.body, listeners).unwrap();
    assert!(heard(&t, t.body));
}

#[test]
fn listeners_outside_the_targets_shadow_tree_count() {
    for place in 0..3 {
        for capture in [false, true] {
            let mut t = tree();
            let host = elem(&mut t.dom, "div");
            assert!(t.dom.append_child(t.body, host));
            let root = t.dom.attach_shadow(host, ShadowRootMode::Closed).unwrap();
            let inner = elem(&mut t.dom, "span");
            assert!(t.dom.append_child(root, inner));
            assert!(!heard(&t, inner));
            let entity = [host, t.body, t.active.window][place];
            add_listener(&mut t.dom, entity, "keydown", capture);
            assert!(heard(&t, inner), "capture={capture} place={place}");
        }
    }
}
