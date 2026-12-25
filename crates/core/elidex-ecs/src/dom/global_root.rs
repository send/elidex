//! The entities that stand for the global objects: the Window and a worker's global
//! scope. Neither is a Node.

use std::time::{Duration, Instant};

use hecs::Entity;

use crate::components::NodeKind;

use super::EcsDom;

/// The *transient activation duration* (HTML §6.4.1). The specification leaves the
/// number open ("at most a few seconds").
pub const TRANSIENT_ACTIVATION_DURATION: Duration = Duration::from_secs(5);

/// A Window's *last activation timestamp* (HTML §6.4.1). A Window without it was never
/// activated or its activation was consumed: the timestamp is an infinity, for which
/// there is no transient activation.
struct UserActivation(Instant);

impl EcsDom {
    /// Create a Window root entity (WHATWG HTML §7.2.2).
    ///
    /// The Window entity is **not** a Node and does **not** participate in
    /// the DOM tree: it carries only the [`NodeKind::Window`] component and
    /// has no `TreeRelation`. It exists purely as a stable ECS address so
    /// that the scripting layer can attach `EventListeners` / other
    /// window-scoped component data to a single entity per `Vm`.
    pub fn create_window_root(&mut self) -> Entity {
        self.world.spawn((NodeKind::Window,))
    }

    /// Locate the single [`NodeKind::Window`] entity, if one exists.
    ///
    /// One Window entity is created per `Vm` (via [`Self::create_window_root`]
    /// at bind time). Engine-independent consumers (e.g. the inline
    /// event-handler detector routing `<body>` WindowEventHandlers content
    /// attributes to the Window per WHATWG HTML §8.1.8.2) need it without a
    /// VM-side handle. Linear scan — only invoked off the hot path (a body
    /// element gaining a WindowEventHandlers `on*` attribute).
    #[must_use]
    pub fn window_entity(&self) -> Option<Entity> {
        self.world
            .query::<(Entity, &NodeKind)>()
            .iter()
            .find(|(_, kind)| matches!(**kind, NodeKind::Window))
            .map(|(entity, _)| entity)
    }

    /// Create a worker global scope root entity (WHATWG HTML §10.2.1.1).
    ///
    /// The worker realm's analog of [`create_window_root`](Self::create_window_root):
    /// the entity carries only the [`NodeKind::Worker`] component, has no
    /// `TreeRelation`, and exists purely as a stable ECS address for the
    /// worker scope's `EventListeners`. One per worker `Vm`.
    pub fn create_worker_global_scope_root(&mut self) -> Entity {
        self.world.spawn((NodeKind::Worker,))
    }

    /// Locate the worker-global-scope entity, if one exists **unambiguously**.
    ///
    /// **Worker-VM DOMs only**: a worker `Vm`'s `EcsDom` holds exactly one
    /// [`NodeKind::Worker`] entity (the worker scope, created at bind time), so
    /// the lookup is unambiguous and returns it. A *main*-VM DOM may hold many
    /// `NodeKind::Worker` entities (one per main-side `Worker` object) — this
    /// helper is not meant for that DOM, so rather than return an arbitrary one
    /// it returns `None` when zero **or more than one** `Worker` entity exists.
    /// Misuse on a main DOM therefore fails safe (no silent misrouting) instead
    /// of resolving to a random `Worker` handle. Linear scan (stops after the
    /// second hit) — only invoked off the hot path (worker bind / WEH routing).
    #[must_use]
    pub fn worker_scope_entity(&self) -> Option<Entity> {
        let mut query = self.world.query::<(Entity, &NodeKind)>();
        let mut workers = query
            .iter()
            .filter(|(_, kind)| matches!(**kind, NodeKind::Worker))
            .map(|(entity, _)| entity);
        match (workers.next(), workers.next()) {
            (Some(entity), None) => Some(entity),
            _ => None,
        }
    }

    /// Set the last activation timestamp of `window` to `now` (HTML §6.4.2,
    /// *activation notification* step 5.1).
    ///
    /// # Panics
    ///
    /// Panics if `window` is not alive.
    pub fn notify_user_activation(&mut self, window: Entity, now: Instant) {
        debug_assert_eq!(self.node_kind(window), Some(NodeKind::Window));
        self.world
            .insert_one(window, UserActivation(now))
            .expect("live window");
    }

    /// Whether `window` has *transient activation* at `now` (HTML §6.4.1).
    #[must_use]
    pub fn has_transient_activation(&self, window: Entity, now: Instant) -> bool {
        self.world
            .get::<&UserActivation>(window)
            .is_ok_and(|last| last.0 <= now && now < last.0 + TRANSIENT_ACTIVATION_DURATION)
    }

    /// *Consume user activation* of this one `window` (HTML §6.4.2, step 5). The caller
    /// walks the Windows of the tree (steps 2 to 4).
    pub fn consume_user_activation(&mut self, window: Entity) {
        let _ = self.world.remove_one::<UserActivation>(window);
    }
}
