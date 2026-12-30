//! The scroll offset of a scroll container: the one place that writes it.

use elidex_plugin::{Size, Vector};
use hecs::Entity;

use crate::{EcsDom, ScrollState};

/// Where history, a fragment or a restore wants a Document to be scrolled to. It waits here
/// for the next layout, which gives the range that it is clamped to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WantedScroll(pub Vector);

/// The committed scroll offset of `target`, zero if it has none.
#[must_use]
pub fn scroll_offset(dom: &EcsDom, target: Entity) -> Vector {
    dom.world()
        .get::<&ScrollState>(target)
        .map_or(Vector::<f32>::ZERO, |state| state.scroll_offset)
}

/// Commit the [`ScrollState`] of `target` after a layout: the sizes that the layout gave,
/// and `wanted`, or else the offset that it has, clamped to them. Returns whether the
/// offset differs from the one committed before.
pub fn commit_scroll(
    dom: &mut EcsDom,
    target: Entity,
    scroll_size: Size,
    client_size: Size,
    wanted: Option<Vector>,
) -> bool {
    let before = scroll_offset(dom, target);
    let mut state = ScrollState {
        scroll_offset: wanted.unwrap_or(before),
        scroll_size,
        client_size,
    };
    state.clamp_scroll();
    let moved = state.scroll_offset != before;
    dom.world_mut().insert_one(target, state).is_ok() && moved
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
            let content = Size::new(100., height);
            let wanted = wanted.map(|y| Vector::new(0., y));
            assert_eq!(
                commit_scroll(&mut dom, target, content, client, wanted),
                moved,
                "{height} {wanted:?}"
            );
            let state = (*dom.world().get::<&ScrollState>(target).unwrap()).clone();
            assert_eq!(state.scroll_offset, Vector::new(0., committed));
            assert_eq!((state.scroll_size, state.client_size), (content, client));
        }
    }

    #[test]
    fn a_despawned_target_does_not_move() {
        let mut dom = EcsDom::new();
        let target = dom.create_document_root();
        dom.world_mut().despawn(target).unwrap();
        let (content, client) = (Size::new(100., 200.), Size::new(100., 100.));
        let wanted = Some(Vector::new(0., 50.));
        assert!(!commit_scroll(&mut dom, target, content, client, wanted));
    }
}
