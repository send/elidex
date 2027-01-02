//! Parent-owned membership of the prefix admitted by the physical edge verifier.
use super::{EcsDom, StructuralStop};
use hashbrown::HashTable;
use hecs::Entity;
use std::hash::{BuildHasher, RandomState};

const PREFIX_CHUNK: usize = 64;

pub(in crate::dom) struct CheckedPrefix {
    revision: u64,
    // The table stores positions. Building it reads each admitted ID once
    // and leaves the ID itself in its original allocation.
    chunks: Vec<Vec<Entity>>,
    positions: HashTable<(usize, usize)>,
    hasher: RandomState,
    stop: Result<(), StructuralStop>,
}

impl CheckedPrefix {
    pub(in crate::dom) fn membership(&self, child: Entity) -> (bool, Result<(), StructuralStop>) {
        #[cfg(any(test, feature = "fixtures"))]
        PROBES.with(|n| n.set(n.get() + 1));
        (self.contains(child), self.stop)
    }

    fn contains(&self, child: Entity) -> bool {
        self.positions
            .find(self.hasher.hash_one(child), |&(chunk, offset)| {
                self.chunks[chunk][offset] == child
            })
            .is_some()
    }
}

#[cfg(any(test, feature = "fixtures"))]
thread_local! {
    static BUILDS: std::cell::RefCell<std::collections::HashMap<Entity, usize>> = std::cell::RefCell::default();
    static SEQUENTIAL_IDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static PROBES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

// Count sequential ID reads and copies during prefix construction.
#[cfg(any(test, feature = "fixtures"))]
fn count_sequential_id() {
    SEQUENTIAL_IDS.with(|n| n.set(n.get() + 1));
}

impl EcsDom {
    // All production relation installations (ordinary nodes, documents, shadow roots
    // and shallow clones) and both destruction paths pass these boundaries.
    pub(in crate::dom) fn spawn_with_link_revision(
        &mut self,
        kind: crate::NodeKind,
        bundle: impl hecs::DynamicBundle,
    ) -> Entity {
        if bundle.has::<crate::components::TreeRelation>() {
            self.advance_link_revision();
        }
        let node = self.world.spawn(bundle);
        if matches!(
            kind,
            crate::NodeKind::Document | crate::NodeKind::DocumentFragment
        ) {
            self.world
                .insert_one(node, crate::dom::id_index::IdIndex::default())
                .expect("new root");
        }
        node
    }

    pub(in crate::dom) fn despawn_with_link_revision(&mut self, entity: Entity) {
        self.advance_link_revision();
        self.release_images(entity);
        self.despawn_indexed_entity(entity);
    }

    pub(in crate::dom) fn advance_link_revision(&mut self) {
        self.link_revision = self.link_revision.wrapping_add(1);
        if self.link_revision == 0 {
            self.clear_checked_prefixes();
        }
    }

    fn clear_checked_prefixes(&mut self) {
        let parents: Vec<_> = self
            .world
            .query::<(Entity, &CheckedPrefix)>()
            .iter()
            .map(|(parent, _)| parent)
            .collect();
        for parent in parents {
            let _ = self.world.remove_one::<CheckedPrefix>(parent);
        }
    }

    /// Discard only checked physical membership for cold-read measurement.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn clear_checked_membership_fixture(&mut self) {
        self.clear_checked_prefixes();
    }

    /// Snapshot builds for this parent, total sequential ID reads/copies and indexed lookups on this thread.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn checked_membership_work_fixture(&self, parent: Entity) -> [usize; 3] {
        [
            BUILDS.with(|m| m.borrow().get(&parent).copied().unwrap_or(0)),
            SEQUENTIAL_IDS.with(std::cell::Cell::get),
            PROBES.with(std::cell::Cell::get),
        ]
    }

    pub(in crate::dom) fn build_checked_prefix(&self, parent: Entity) -> CheckedPrefix {
        #[cfg(any(test, feature = "fixtures"))]
        BUILDS.with(|m| *m.borrow_mut().entry(parent).or_default() += 1);
        // Start small for narrow lists. Only chunk descriptors move when the outer
        // vector grows. Previously admitted IDs stay at the same address.
        let mut chunks: Vec<Vec<Entity>> = Vec::new();
        let mut len: usize = 0;
        let result = self.verify_child_prefix(parent, parent, |child| {
            if chunks
                .last()
                .is_none_or(|chunk| chunk.len() == chunk.capacity())
            {
                chunks.push(Vec::with_capacity((len + 1).min(PREFIX_CHUNK)));
            }
            #[cfg(any(test, feature = "fixtures"))]
            count_sequential_id();
            let chunk = chunks.last_mut().expect("current chunk");
            #[cfg(any(test, feature = "fixtures"))]
            assert!(
                chunk.len() < chunk.capacity(),
                "staging must not relocate previous IDs"
            );
            chunk.push(child);
            len += 1;
        });
        let hasher = RandomState::new();
        let mut positions = HashTable::with_capacity(len);
        for (chunk_index, chunk) in chunks.iter().enumerate() {
            for (offset, child) in chunk.iter().enumerate() {
                #[cfg(any(test, feature = "fixtures"))]
                count_sequential_id();
                positions.insert_unique(
                    hasher.hash_one(child),
                    (chunk_index, offset),
                    |&(c, i)| {
                        // Only growth calls this closure; count the actual rehash read.
                        #[cfg(any(test, feature = "fixtures"))]
                        count_sequential_id();
                        hasher.hash_one(chunks[c][i])
                    },
                );
            }
        }
        let mut prefix = CheckedPrefix {
            revision: self.link_revision,
            chunks,
            positions,
            hasher,
            stop: Ok(()),
        };
        prefix.stop = result.map_err(|error| error.classify(|child, _| prefix.contains(child)));
        prefix
    }

    pub(in crate::dom) fn checked_prefix(
        &self,
        parent: Entity,
    ) -> Option<hecs::Ref<'_, CheckedPrefix>> {
        self.world
            .get::<&CheckedPrefix>(parent)
            .ok()
            .filter(|prefix| prefix.revision == self.link_revision)
    }

    pub(in crate::dom) fn prepare_checked_prefix(&mut self, parent: Entity) {
        if self.checked_prefix(parent).is_none() {
            let prefix = self.build_checked_prefix(parent);
            let _ = self.world.insert_one(parent, prefix);
        }
    }
}
