//! WHATWG DOM §4.2.3 and §4.10. Versions for consumers of the
//! children changed steps. Only tracked parents carry this component.
use super::{EcsDom, Entity, MutationEvent};

#[derive(Default)]
struct ChildrenVersion {
    generation: u64,
    suspended: bool,
}

impl EcsDom {
    /// Subscribe lazily to direct child changes, returning the current version.
    pub fn track_children_version(&mut self, parent: Entity) -> u64 {
        if let Ok(version) = self.world.get::<&ChildrenVersion>(parent) {
            return version.generation;
        }
        // A removed entity cannot receive further child mutations.
        if self
            .world
            .insert_one(parent, ChildrenVersion::default())
            .is_ok()
        {
            self.versions.tracks_children = true;
        }
        0
    }

    pub(super) fn record_text_change(&self, event: &MutationEvent<'_>) {
        if let MutationEvent::TextChange { node, .. } | MutationEvent::ReplaceData { node, .. } =
            *event
        {
            if let Some(parent) = self.get_parent(node) {
                self.record_children_change(parent);
            }
        }
    }

    pub(super) fn record_children_change(&self, parent: Entity) {
        if let Ok(mut version) = self.world.get::<&mut ChildrenVersion>(parent) {
            if !version.suspended {
                version.generation = version.generation.wrapping_add(1);
            }
        }
    }

    /// A consumer mirroring its own edits to the child list can suppress
    /// its version while all other DOM invalidations still run.
    pub fn preserving_children_version<R>(
        &mut self,
        parent: Entity,
        update: impl FnOnce(&mut Self) -> R,
    ) -> R {
        struct Restore<'a>(&'a mut EcsDom, Entity, bool);
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                if let Ok(mut version) = self.0.world.get::<&mut ChildrenVersion>(self.1) {
                    version.suspended = self.2;
                }
            }
        }
        let old = self
            .world
            .get::<&mut ChildrenVersion>(parent)
            .is_ok_and(|mut v| std::mem::replace(&mut v.suspended, true));
        let guard = Restore(self, parent, old);
        update(guard.0)
    }
}

#[test]
fn tracks_direct_child_edits_even_without_a_dispatcher() {
    let mut dom = EcsDom::new();
    let style = dom.create_element_ownerless_fixture("style", crate::Attributes::default());
    let text = dom.create_text_ownerless_fixture("p{}");
    assert_eq!(dom.track_children_version(style), 0);
    assert!(dom.append_child(style, text));
    assert_eq!(dom.track_children_version(style), 1);
    assert!(dom.set_text_data(text, "p{}").is_some());
    assert_eq!(dom.track_children_version(style), 2);
    dom.preserving_children_version(style, |dom| {
        assert!(dom.remove_child(style, text));
        assert!(dom.append_child(style, text));
    });
    assert_eq!(dom.track_children_version(style), 2);
    assert!(dom.remove_child(style, text));
    assert_eq!(dom.track_children_version(style), 3);
}

#[test]
fn starts_tracking_after_unobserved_edits() {
    let mut dom = EcsDom::new();
    let style = dom.create_element_ownerless_fixture("style", crate::Attributes::default());
    let text = dom.create_text_ownerless_fixture("p{}");
    assert!(dom.append_child(style, text));
    assert!(dom.set_text_data(text, "a{}").is_some());
    assert!(!dom.versions.tracks_children);
    assert_eq!(dom.track_children_version(style), 0);
    assert!(dom.set_text_data(text, "b{}").is_some());
    assert_eq!(dom.track_children_version(style), 1);
}
