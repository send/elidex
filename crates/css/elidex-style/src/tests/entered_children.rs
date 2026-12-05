//! Compare the actual cascade call stack to the provisional LC child reader.
use super::*;
use std::cell::RefCell;

type Trace = Vec<(Entity, Vec<Entity>)>;
thread_local! { static STACK: RefCell<Option<Trace>> = const { RefCell::new(None) }; }

pub(super) struct Recording;
impl Recording {
    pub(super) fn start() -> Self {
        STACK.with_borrow_mut(|stack| assert!(stack.replace(Vec::new()).is_none()));
        Self
    }
}
impl Drop for Recording {
    fn drop(&mut self) {
        STACK.with_borrow_mut(|stack| {
            stack.take();
        });
    }
}

pub(crate) fn enter(node: Entity) {
    STACK.with_borrow_mut(|stack| {
        if let Some(trace) = stack {
            if let Some((_, children)) = trace.last_mut() {
                children.push(node);
            }
            trace.push((node, Vec::new()));
        }
    });
}

pub(crate) fn leave(dom: &EcsDom, node: Entity) {
    STACK.with_borrow_mut(|stack| {
        if let Some(trace) = stack {
            let (owner, actual) = trace.pop().unwrap();
            assert_eq!(owner, node);
            let (expected, stop) = dom.checked_composed_children(owner);
            assert_eq!(stop, Ok(()), "owner {owner:?}");
            let eligible = |e: &Entity| {
                (dom.is_element(*e) || dom.world().get::<&TextContent>(*e).is_ok())
                    && dom.world().get::<&PseudoElementMarker>(*e).is_err()
            };
            let actual: Vec<_> = actual.into_iter().filter(eligible).collect();
            let expected: Vec<_> = expected.into_iter().filter(eligible).collect();
            assert_eq!(actual, expected, "cascade children of {owner:?}");
        }
    });
}

#[test]
fn full_ordinary_width_includes_last_text_or_element_on_both_passes() {
    let _trace = Recording::start();
    for width in [31, 32, 33] {
        let (mut dom, _, _, body) = build_simple_dom();
        for i in 0..width {
            let node = if i % 2 == 0 {
                dom.create_element_ownerless_fixture("i", Attributes::default())
            } else {
                dom.create_text_ownerless_fixture("text")
            };
            assert!(dom.append_child(body, node));
        }
        assert_eq!(dom.checked_composed_children(body).0.len(), width);
        for _ in 0..2 {
            resolve_styles(&mut dom, &[], Size::new(800.0, 600.0));
        }
    }
}

#[test]
fn reversed_list_markers_and_cascade_order_survive_slot_edits() {
    for case in ["moved", "unassigned", "hidden"] {
        let (mut dom, _, _, body) = build_simple_dom();
        let append = |dom: &mut EcsDom, parent, tag| {
            let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
            assert!(dom.append_child(parent, node));
            node
        };
        let list = append(&mut dom, body, "ol");
        dom.set_attribute(list, "reversed", "");
        let first = append(&mut dom, list, "li");
        let host = append(&mut dom, list, "section");
        let trailing_item = append(&mut dom, list, "li");
        let root = dom
            .attach_shadow_with_init(
                host,
                elidex_ecs::ShadowInit {
                    slot_assignment: elidex_ecs::SlotAssignmentMode::Manual,
                    ..Default::default()
                },
            )
            .unwrap();
        let slot = append(&mut dom, root, "slot");
        let light = append(&mut dom, host, "li");
        if case == "moved" {
            assert!(dom.append_child(list, slot));
        } else if case == "hidden" {
            let sheet = append(&mut dom, root, "style");
            let rule = dom.create_text_ownerless_fixture("::slotted(li){display:none}");
            assert!(dom.append_child(sheet, rule));
            dom.slot_assign(slot, vec![light]).unwrap();
        }
        let _recording = Recording::start();
        for _ in 0..2 {
            resolve_styles(&mut dom, &[], Size::new(800., 600.));
            if case == "hidden" {
                assert_eq!(get_style(&dom, light).display, Display::None);
            }
            for (item, expected) in [(first, "2"), (trailing_item, "1")] {
                assert_eq!(
                    dom.world()
                        .get::<&elidex_ecs::ListItemMarker>(item)
                        .unwrap()
                        .0,
                    expected,
                    "{case}"
                );
            }
        }
    }
}
