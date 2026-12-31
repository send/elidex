//! The scroll offset of a scroll container: the one place that writes it.

use elidex_plugin::{Size, Vector};
use hecs::Entity;

use crate::{EcsDom, ScrollRange, ScrollState};

/// Where history, a fragment or a restore wants a Document to be scrolled to. It waits here
/// for the next layout, which gives the range that it is clamped to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WantedScroll(pub Vector);

/// The committed scroll offset of `target`, zero if it has none.
#[must_use]
pub fn scroll_offset(dom: &EcsDom, target: Entity) -> Vector {
    if !dom.is_document_root(target) && !dom.is_connected(target) {
        return Vector::<f32>::ZERO;
    }
    stored_offset(dom, target)
}

fn stored_offset(dom: &EcsDom, target: Entity) -> Vector {
    dom.world()
        .get::<&ScrollState>(target)
        .map_or(Vector::<f32>::ZERO, |state| state.scroll_offset)
}

/// Commit the [`ScrollState`] of `target` after a layout: the range and client size,
/// and `wanted`, or else the offset that it has, clamped to them. Returns whether the
/// offset differs from the one committed before.
pub fn commit_scroll(
    dom: &mut EcsDom,
    target: Entity,
    range: ScrollRange,
    client_size: Size,
    wanted: Option<Vector>,
) -> bool {
    let before = stored_offset(dom, target);
    let mut state = ScrollState {
        range,
        scroll_offset: wanted.unwrap_or(before),
        client_size,
    };
    state.clamp_scroll();
    let moved = state.scroll_offset != before;
    if dom.world_mut().insert_one(target, state).is_err() || !moved {
        return false;
    }
    if let Some(doc) = dom.document_root() {
        let revision = dom.world().get::<&ScrollRevision>(doc).map_or(0, |v| v.0);
        let _ = dom
            .world_mut()
            .insert_one(doc, ScrollRevision(revision.wrapping_add(1)));
    }
    true
}

/// Version of committed offsets on this document. Not a layout input.
#[derive(Clone, Copy, Default)]
pub struct ScrollRevision(pub u64);

/// CSSOM View §6. A disconnected box cannot be scrolled.
pub fn scroll_to(dom: &mut EcsDom, target: Entity, wanted: Vector) -> bool {
    if !dom.is_connected(target) {
        return false;
    }
    let Some((range, client)) = dom
        .world()
        .get::<&ScrollState>(target)
        .ok()
        .map(|s| (s.range, s.client_size))
    else {
        return false;
    };
    commit_scroll(dom, target, range, client, Some(wanted))
}

/// Reconcile only after screen layout. Detaching and reattaching in the
/// same document between two layouts preserves the offset.
pub fn reconcile_scroll(
    dom: &mut EcsDom,
    areas: impl Iterator<Item = (Entity, ScrollRange, Size)>,
) {
    let mut stale: std::collections::HashSet<_> = dom
        .world()
        .query::<(Entity, &ScrollState)>()
        .iter()
        .filter_map(|(e, _)| (!dom.is_document_root(e)).then_some(e))
        .collect();
    for (node, range, client) in areas {
        stale.remove(&node);
        commit_scroll(dom, node, range, client, None);
    }
    for node in stale {
        let _ = dom.world_mut().remove_one::<ScrollState>(node);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_commit_writes_the_sizes_and_tells_whether_the_offset_moved() {
        let mut dom = EcsDom::new();
        let target = dom.create_document_root();
        assert_eq!(scroll_offset(&dom, target), Vector::<f32>::ZERO);
        let client = Size::new(100., 100.);
        // The height of the content, the wanted offset, the committed one, and the answer.
        for (height, wanted, committed, moved) in [
            (200., None, 0., false),
            (200., Some(50.), 50., true),
            (200., Some(999.), 100., true),
            (200., Some(999.), 100., false),
            (400., None, 100., false),
            (400., Some(250.), 250., true),
            (150., None, 50., true),
            (50., None, 0., true),
            (50., Some(-10.), 0., false),
        ] {
            let range = ScrollRange::from_sizes(Size::new(100., height), client);
            let wanted = wanted.map(|y| Vector::new(0., y));
            assert_eq!(
                commit_scroll(&mut dom, target, range, client, wanted),
                moved,
                "{height} {wanted:?}"
            );
            let state = (*dom.world().get::<&ScrollState>(target).unwrap()).clone();
            assert_eq!(state.scroll_offset, Vector::new(0., committed));
            assert_eq!((state.range, state.client_size), (range, client));
        }
    }

    #[test]
    fn malformed_edges_and_requests_cannot_displace_the_origin() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let client = Size::new(100., 100.);
        let range = ScrollRange::new(Vector::new(1., f32::NAN), Vector::new(-1., 2.));
        assert_eq!(range.min(), Vector::<f32>::ZERO);
        assert_eq!(range.max(), Vector::new(0., 2.));
        assert!(!commit_scroll(
            &mut dom,
            doc,
            range,
            client,
            Some(Vector::new(1., f32::NAN))
        ));
        assert!(commit_scroll(
            &mut dom,
            doc,
            range,
            client,
            Some(Vector::new(f32::NEG_INFINITY, f32::INFINITY))
        ));
        assert_eq!(scroll_offset(&dom, doc), range.max());
        assert_eq!(
            ScrollRange::from_sizes(Size::new(f32::NAN, f32::INFINITY), client),
            ScrollRange::default()
        );
    }

    #[test]
    fn signed_scroll_survives_requests_until_layout_shrinks_or_removes_the_range() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let node = dom.create_element_ownerless_fixture("div", crate::Attributes::default());
        assert!(dom.append_child(doc, node));
        let client = Size::new(100., 100.2);
        let mut range = ScrollRange::new(Vector::new(-100., -200.), Vector::new(100., 0.));
        reconcile_scroll(&mut dom, [(node, range, client)].into_iter());
        assert!(!scroll_to(&mut dom, node, Vector::new(0., 1.)));
        assert!(dom.world().get::<&ScrollRevision>(doc).is_err());
        assert!(scroll_to(&mut dom, node, Vector::new(-300., -201.)));
        assert_eq!(scroll_offset(&dom, node), range.min());
        assert!(scroll_to(&mut dom, node, Vector::new(120., -150.)));
        assert_eq!(scroll_offset(&dom, node), Vector::new(100., -150.));
        range = ScrollRange::new(Vector::new(-100., -50.), range.max());
        reconcile_scroll(&mut dom, [(node, range, client)].into_iter());
        assert_eq!(scroll_offset(&dom, node), Vector::new(100., -50.));
        assert_eq!(dom.world().get::<&ScrollRevision>(doc).unwrap().0, 3);
        reconcile_scroll(&mut dom, std::iter::empty());
        assert!(dom.world().get::<&ScrollState>(node).is_err());
    }

    #[test]
    fn a_despawned_target_does_not_move() {
        let mut dom = EcsDom::new();
        let target = dom.create_document_root();
        dom.world_mut().despawn(target).unwrap();
        let client = Size::new(100., 100.);
        let range = ScrollRange::from_sizes(Size::new(100., 200.), client);
        let wanted = Some(Vector::new(0., 50.));
        assert!(!commit_scroll(&mut dom, target, range, client, wanted));
    }
}
