//! Identity of a `hecs::World`, and the check that a holder of entity handles
//! stays with one.
//!
//! Entity bits mean something only inside the World that issued them. Each
//! [`EcsDom`] spawns one dedicated entity whose only component is that World's
//! token, so the token is stored in the space it identifies and moves with it
//! (an `EcsDom` that moves in memory keeps it; a World that is swapped,
//! replaced or cleared does not). **[VM-defined]**: no spec defines Worlds.

use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU64, Ordering};

use hecs::{Entity, World};

use super::EcsDom;

/// The last token value issued, process-wide.
static LAST_TOKEN: AtomicU64 = AtomicU64::new(0);

/// Identity of one World: a component on that World's one dedicated entity.
#[derive(PartialEq, Eq)]
struct WorldToken(NonZeroU64);

impl WorldToken {
    /// Issue the value after the one `counter` holds.
    ///
    /// # Panics
    ///
    /// Once `counter` is at `u64::MAX`, on every later call too: the counter
    /// stays there, so no value is issued twice even if a panic is caught.
    fn mint(counter: &AtomicU64) -> Self {
        // Only uniqueness of the counter is used; nothing is published through
        // it.
        let last = counter
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |last| {
                last.checked_add(1)
            })
            .expect("World identity counter is exhausted");
        Self(NonZeroU64::MIN.saturating_add(last))
    }
}

/// Spawns the dedicated entity. Called once, by [`EcsDom::new`].
pub(super) fn spawn_world_identity(world: &mut World) -> Entity {
    world.spawn((WorldToken::mint(&LAST_TOKEN),))
}

/// The World a holder of entity handles belongs to.
///
/// Unset until the first [`EcsDom::claim_binding`], and the same World for good
/// afterwards. It can only be presented to a World: it cannot be read, compared,
/// printed or copied.
#[must_use]
pub struct WorldBinding(Option<WorldToken>);

impl WorldBinding {
    /// A binding that belongs to no World yet.
    pub const fn unbound() -> Self {
        Self(None)
    }
}

impl EcsDom {
    /// Claim `binding` for this World, or check that it already belongs to it.
    ///
    /// # Panics
    ///
    /// In release builds too, if `binding` already belongs to another World, or
    /// if this World has lost its identity (its `hecs::World` was cleared or
    /// replaced).
    #[track_caller]
    pub fn claim_binding(&self, binding: &mut WorldBinding) {
        let Ok(token) = self.world.get::<&WorldToken>(self.world_identity) else {
            panic!("EcsDom::claim_binding: this World has no identity");
        };
        match &binding.0 {
            None => binding.0 = Some(WorldToken(token.0)),
            Some(held) => assert!(
                *held == *token,
                "EcsDom::claim_binding: this binding belongs to another World"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    use super::*;

    fn claimed(dom: &EcsDom) -> WorldBinding {
        let mut binding = WorldBinding::unbound();
        dom.claim_binding(&mut binding);
        binding
    }

    fn panic_message(f: impl FnOnce()) -> String {
        let payload = catch_unwind(AssertUnwindSafe(f)).expect_err("did not panic");
        match payload.downcast::<String>() {
            Ok(message) => *message,
            Err(payload) => payload
                .downcast_ref::<&str>()
                .map(|message| (*message).to_owned())
                .expect("a string panic"),
        }
    }

    #[test]
    fn a_claim_sets_an_unset_binding_and_accepts_its_own_world() {
        let dom = EcsDom::new();
        let mut binding = claimed(&dom);
        assert!(binding.0.is_some());
        dom.claim_binding(&mut binding);
    }

    #[test]
    fn a_binding_of_another_world_is_refused_and_unchanged() {
        let own = EcsDom::new();
        let other = EcsDom::new();
        let mut binding = claimed(&own);
        let message = panic_message(|| other.claim_binding(&mut binding));
        assert!(message.contains("belongs to another World"), "{message}");
        own.claim_binding(&mut binding);
    }

    #[test]
    fn a_world_without_its_token_is_refused_and_it_is_not_made_again() {
        let mut dom = EcsDom::new();
        let mut set = claimed(&dom);
        dom.world.clear();
        let mut unset = WorldBinding::unbound();
        for binding in [&mut unset, &mut set] {
            let message = panic_message(|| dom.claim_binding(binding));
            assert!(message.contains("has no identity"), "{message}");
        }
        assert!(unset.0.is_none());
        assert!(set.0.is_some());
    }

    #[test]
    fn a_counter_at_its_last_value_issues_nothing() {
        let counter = AtomicU64::new(u64::MAX);
        for _ in 0..2 {
            let message = panic_message(|| {
                let _ = WorldToken::mint(&counter);
            });
            assert!(message.contains("exhausted"), "{message}");
        }
        assert_eq!(counter.load(Ordering::Relaxed), u64::MAX);
    }

    #[test]
    fn the_last_value_is_issued_once() {
        let counter = AtomicU64::new(u64::MAX - 1);
        assert_eq!(WorldToken::mint(&counter).0.get(), u64::MAX);
        let _ = panic_message(|| {
            let _ = WorldToken::mint(&counter);
        });
    }

    #[test]
    fn two_worlds_never_share_a_binding() {
        let first = EcsDom::new();
        let second = EcsDom::new();
        assert_ne!(
            claimed(&first).0.map(|t| t.0),
            claimed(&second).0.map(|t| t.0)
        );
    }

    #[test]
    fn two_bindings_claim_one_world() {
        let dom = EcsDom::new();
        let mut first = claimed(&dom);
        let mut second = claimed(&dom);
        dom.claim_binding(&mut first);
        dom.claim_binding(&mut second);
    }

    #[test]
    fn a_despawned_identity_is_refused_also_after_its_index_is_reused() {
        let mut dom = EcsDom::new();
        let identity = dom.world_identity;
        let mut binding = claimed(&dom);
        dom.world.despawn(identity).unwrap();
        let message = panic_message(|| dom.claim_binding(&mut binding));
        assert!(message.contains("has no identity"), "{message}");
        let reused = dom.world.spawn((1_u32,));
        assert_eq!(reused.id(), identity.id());
        let message = panic_message(|| dom.claim_binding(&mut binding));
        assert!(message.contains("has no identity"), "{message}");
    }

    #[test]
    fn the_identity_entity_is_no_part_of_the_dom() {
        let mut dom = EcsDom::new();
        let identity = dom.world_identity;
        let document = dom.create_document_root();
        let window = dom.create_window_root();
        let worker = dom.create_worker_global_scope_root();
        let element = dom.create_element_ownerless_fixture("div", crate::Attributes::default());
        assert!(dom.append_child(document, element));
        assert_eq!(dom.document_root(), Some(document));
        assert_eq!(dom.node_kind(window), Some(crate::NodeKind::Window));
        assert_eq!(dom.worker_scope_entity(), Some(worker));
        assert!(!dom.query_by_tag("div").contains(&identity));
        assert_eq!(dom.node_kind(identity), None);
        assert_eq!(dom.get_parent(identity), None);
    }

    /// The control of the `disallowed-methods` entries in `clippy.toml`: a path
    /// that stops resolving leaves its `expect` unfulfilled, which `-D warnings`
    /// turns into an error.
    #[test]
    fn clippy_resolves_the_forbidden_hecs_calls() {
        use hecs::World as Aliased;

        let mut source = Aliased::new();
        let mut target = Aliased::new();
        let moved = source.spawn((1_u32,));
        let placed = source.spawn((2_u32,));
        let mut column = hecs::ColumnBatchType::new();
        column.add::<u32>();
        let batch = column.into_batch(1);
        assert!(batch.writer::<u32>().unwrap().push(3).is_ok());
        let Ok(batch) = batch.build() else {
            panic!("the one row was written");
        };

        #[expect(clippy::disallowed_methods)]
        let taken = Aliased::take(&mut source, moved).map(drop);
        assert!(taken.is_ok());
        #[expect(clippy::disallowed_methods)]
        hecs::World::spawn_at(&mut target, moved, (4_u32,));
        #[expect(clippy::disallowed_methods)]
        target.spawn_column_batch_at(&[placed], batch);
        #[expect(clippy::disallowed_methods)]
        target.set_freelist(&[]);
        assert_eq!(target.len(), 2);
    }
}
