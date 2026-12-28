use super::*;
use elidex_plugin::DomString;
use elidex_script_session::{character_data_record, MutationKind, MutationRecord};

fn removal(
    record: &MutationRecord,
    parent: Entity,
    node: Entity,
    prev: Option<Entity>,
    next: Option<Entity>,
    connected: bool,
) {
    assert_eq!(record.kind, MutationKind::ChildList);
    assert_eq!(record.target, parent);
    assert_eq!(record.removed_nodes, [node]);
    assert_eq!(record.previous_sibling, prev);
    assert_eq!(record.next_sibling, next);
    assert_eq!(record.parent_was_connected, connected);
    assert!(record.old_value.is_none());
}

fn change(record: &MutationRecord, survivor: Entity, old: &str) {
    assert_eq!(record.kind, MutationKind::CharacterData);
    assert_eq!(record.target, survivor);
    assert!(record.removed_nodes.is_empty());
    assert!(record.previous_sibling.is_none());
    assert!(record.next_sibling.is_none());
    assert_eq!(record.old_value, Some(DomString::from(old)));
}

#[test]
fn normalize_stages_each_effect_in_tree_order() {
    for connected in [true, false] {
        let (mut dom, mut session) = setup();
        let p = dom.create_element_ownerless_fixture("p", Attributes::default());
        if connected {
            let doc = dom.create_document_root();
            assert!(dom.append_child(doc, p));
        }
        let [first, empty, second, third] =
            ["A", "", "B", "C"].map(|s| dom.create_text_ownerless_fixture(s));
        assert!(dom.insert_children_before(p, &[first, empty, second, third], None));
        session.push_notify_record(character_data_record(first, "earlier".into()));
        let before = dom.inclusive_descendants_version(p);
        Normalize.invoke(p, &[], &mut session, &mut dom).unwrap();
        let after = dom.inclusive_descendants_version(p);
        assert!(after > before);
        Normalize.invoke(p, &[], &mut session, &mut dom).unwrap();
        assert_eq!(dom.inclusive_descendants_version(p), after);
        assert!(dom.set_text_data(first, "later").is_some());
        let records = session.take_notify_records();
        assert_eq!(records.len(), 6);
        assert!(records
            .iter()
            .all(|r| r.added_nodes.is_empty() && r.attribute_name.is_none()));
        change(&records[0], first, "earlier");
        removal(&records[1], p, empty, Some(first), Some(second), connected);
        change(&records[2], first, "A");
        removal(&records[3], p, second, Some(first), Some(third), connected);
        change(&records[4], first, "AB");
        removal(&records[5], p, third, Some(first), None, connected);
        assert!(session.take_notify_records().is_empty());
    }
}

#[test]
fn normalize_fragment_skips_nested_shadow_tree() {
    let (mut dom, mut session) = setup();
    let frag = dom.create_document_fragment_ownerless_fixture();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    let [first, second, third, fourth] =
        ["A", "B", "C", "D"].map(|s| dom.create_text_ownerless_fixture(s));
    assert!(dom.append_child(host, first));
    let root = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Closed)
        .unwrap();
    assert!(dom.append_child(host, second));
    assert!(dom.insert_children_before(root, &[third, fourth], None));
    let [empty, last_empty] = ["", ""].map(|s| dom.create_text_ownerless_fixture(s));
    assert!(dom.insert_children_before(frag, &[host, empty, last_empty], None));
    Normalize.invoke(frag, &[], &mut session, &mut dom).unwrap();
    let records = session.take_notify_records();
    assert_eq!(records.len(), 4);
    change(&records[0], first, "A");
    removal(&records[1], host, second, Some(first), None, false);
    removal(
        &records[2],
        frag,
        empty,
        Some(host),
        Some(last_empty),
        false,
    );
    removal(&records[3], frag, last_empty, Some(host), None, false);
    assert_eq!(dom.children(root), [third, fourth]);
    Normalize.invoke(root, &[], &mut session, &mut dom).unwrap();
    let records = session.take_notify_records();
    assert_eq!(records.len(), 2);
    change(&records[0], third, "C");
    removal(&records[1], root, fourth, Some(third), None, false);
}

#[test]
fn normalize_versions_match_individual_writes_and_removals() {
    let deltas = [true, false].map(|normalize| {
        let (mut dom, mut session) = setup();
        let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
        let nodes = ["A", "", "B", "C"].map(|s| dom.create_text_ownerless_fixture(s));
        assert!(dom.insert_children_before(parent, &nodes, None));
        let before = dom.authored_revision();
        let version = dom.inclusive_descendants_version(parent);
        if normalize {
            Normalize
                .invoke(parent, &[], &mut session, &mut dom)
                .unwrap();
        } else {
            for (child, data) in nodes[1..].iter().zip([None, Some("AB"), Some("ABC")]) {
                if let Some(text) = data {
                    assert!(dom.set_text_data(nodes[0], text).is_some());
                }
                assert!(dom.remove_child(parent, *child));
                dom.rev_version_preserving_assignment(parent);
            }
        }
        (
            dom.authored_revision() - before,
            dom.inclusive_descendants_version(parent) - version,
        )
    });
    assert_eq!(deltas[0], deltas[1]);
}

#[test]
fn normalize_empty_siblings_around_cdata() {
    let (mut dom, mut session) = setup();
    let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
    let [left, right] = ["", ""].map(|s| dom.create_text_ownerless_fixture(s));
    let cdata = dom.create_text_ownerless_fixture("data");
    dom.world_mut()
        .insert_one(cdata, elidex_ecs::NodeKind::CdataSection)
        .unwrap();
    assert!(dom.insert_children_before(parent, &[left, cdata, right], None));
    Normalize
        .invoke(parent, &[], &mut session, &mut dom)
        .unwrap();
    let records = session.take_notify_records();
    assert_eq!(records.len(), 2);
    removal(&records[0], parent, left, None, Some(cdata), false);
    removal(&records[1], parent, right, Some(cdata), None, false);
}
