//! Connected iframe navigables (HTML §4.8.5 post-connection and removing steps).

use super::EcsDom;
use crate::{Entity, NavigableId, TemplateContentsWalk};
use std::sync::Arc;

// Only the component owns the outer Arc. Cloning the id keeps its
// identity alive without extending the connection.
#[derive(Default)]
pub(super) struct IframeConnection(Option<Arc<NavigableId>>);

// Replaced by the frame registry, independently of DOM connection changes.
struct IframeRegistration(Arc<()>);

/// Installed by the browsing-context owner. Parser and cloned Documents stay inert
/// even when they own a connected subtree in this World.
struct NavigableDocument;

impl EcsDom {
    /// Associate a parsed Document with its navigable (HTML §4.8.5).
    /// Frames parsed before activation become eligible at this boundary.
    pub fn activate_iframe_containers(&mut self, document: Entity) {
        if self.is_document_root(document)
            && self.world.get::<&NavigableDocument>(document).is_err()
        {
            self.world
                .insert_one(document, NavigableDocument)
                .expect("live document");
            self.update_iframe_connections(document, true);
        }
    }

    /// Identity of this container's current connection. Ordinary reconnection
    /// creates a new navigable even when the element and its URL are unchanged.
    #[must_use]
    pub fn iframe_navigable(&self, entity: Entity) -> Option<NavigableId> {
        self.world
            .get::<&IframeConnection>(entity)
            .ok()
            .and_then(|connection| connection.0.as_deref().cloned())
    }

    /// HTML §4.8.5 iframe removing steps. Only the ECS component owns the
    /// current connection. A thread can check it without retaining it or
    /// reading the DOM, including before the shell's next registry scan.
    pub fn iframe_connection_check(
        &self,
        entity: Entity,
    ) -> impl Fn() -> bool + Send + Sync + 'static {
        let token = self.iframe_connection_lifetime(entity);
        move || token.strong_count() != 0
    }

    /// A weak observation of this connection for queued work. Only inspect
    /// the strong count. Upgrading would keep an obsolete connection alive.
    #[must_use]
    pub fn iframe_connection_lifetime(&self, entity: Entity) -> std::sync::Weak<dyn Send + Sync> {
        self.world
            .get::<&IframeConnection>(entity)
            .ok()
            .and_then(|connection| connection.0.as_ref().map(Arc::downgrade))
            .unwrap_or_default()
    }

    /// A document was registered for this container. Only this component
    /// owns the registration, so despawning the element ends it too.
    pub fn register_iframe_document(&mut self, entity: Entity) {
        self.world
            .insert_one(entity, IframeRegistration(Arc::new(())))
            .expect("live frame container");
    }

    /// The registry can retire a frame after its element has gone.
    pub fn unregister_iframe_document(&mut self, entity: Entity) {
        let _ = self.world.remove_one::<IframeRegistration>(entity);
    }

    /// Observe a registration without keeping the registered document current.
    #[must_use]
    pub fn iframe_registration_lifetime(&self, entity: Entity) -> std::sync::Weak<()> {
        self.world
            .get::<&IframeRegistration>(entity)
            .ok()
            .map(|registration| Arc::downgrade(&registration.0))
            .unwrap_or_default()
    }

    fn document_is_root_of_connection(&self, node: Entity) -> bool {
        let root = self.find_tree_root_composed(node);
        self.world.get::<&NavigableDocument>(root).is_ok()
    }

    pub(super) fn update_iframe_connections(&mut self, root: Entity, connected: bool) {
        if self
            .world
            .query::<&IframeConnection>()
            .iter()
            .next()
            .is_none()
        {
            return;
        }
        let is_iframe = |node| self.world.get::<&IframeConnection>(node).is_ok();
        // Most parser insertions connect a leaf.
        let targets =
            if self.get_first_child(root).is_none() && self.get_shadow_root(root).is_none() {
                if !is_iframe(root) {
                    return;
                }
                vec![root]
            } else {
                let mut targets = Vec::new();
                self.for_each_uncapped_shadow_inclusive(
                    root,
                    TemplateContentsWalk::Exclude,
                    &mut |node| {
                        if is_iframe(node) {
                            targets.push(node);
                        }
                    },
                );
                targets
            };
        if targets.is_empty() || (connected && !self.document_is_root_of_connection(root)) {
            return;
        }
        for entity in targets {
            if let Ok(mut connection) = self.world.get::<&mut IframeConnection>(entity) {
                connection.0 = connected.then(|| Arc::new(NavigableId::fresh()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Attributes, ShadowRootMode};

    fn connected_frame() -> (EcsDom, Entity, Entity) {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        dom.activate_iframe_containers(doc);
        let frame = dom.create_element_with_owner(
            "iframe",
            Attributes::default(),
            dom.node_document_for_new_nodes(doc),
        );
        assert!(dom.append_child(doc, frame));
        (dom, doc, frame)
    }

    #[test]
    fn iframe_navigable_follows_the_connection_across_loads() {
        let (mut dom, doc, frame) = connected_frame();
        let first = dom.iframe_navigable(frame).unwrap();
        let connected = dom.iframe_connection_check(frame);
        let original = dom.iframe_connection_lifetime(frame);
        assert_eq!(original.strong_count(), 1);
        for (name, value) in [("srcdoc", "child"), ("src", "/one"), ("src", "/two")] {
            let _ = dom.set_attribute(frame, name, value);
            assert_eq!(dom.iframe_navigable(frame).as_ref(), Some(&first));
        }
        assert!(connected());
        assert!(dom.remove_child(doc, frame));
        assert!(!connected());
        assert!(dom.iframe_navigable(frame).is_none());
        assert!(dom.append_child(doc, frame));
        assert_ne!(dom.iframe_navigable(frame).unwrap(), first);
        assert_eq!(original.strong_count(), 0);
        assert_eq!(dom.iframe_connection_lifetime(frame).strong_count(), 1);
        assert!(!connected());
    }

    #[test]
    fn iframe_navigable_is_unique_across_siblings_and_worlds() {
        let (mut dom, doc, frame) = connected_frame();
        let (other, _, second) = connected_frame();
        assert_eq!(frame, second);
        let sibling = dom.create_element_with_owner(
            "iframe",
            Attributes::default(),
            dom.node_document_for_new_nodes(doc),
        );
        assert!(dom.append_child(doc, sibling));
        let first = dom.iframe_navigable(frame).unwrap();
        let ids = std::collections::HashSet::from([
            first.clone(),
            dom.iframe_navigable(sibling).unwrap(),
            other.iframe_navigable(second).unwrap(),
        ]);
        assert_eq!(ids.len(), 3);
        assert!(ids.contains(&first));
    }

    #[test]
    fn cloned_document_does_not_activate_its_iframe() {
        let (mut dom, doc, frame) = connected_frame();
        let copy = dom
            .clone_subtree(doc, &mut Vec::new(), dom.node_document_for_new_nodes(doc))
            .unwrap();
        let child = dom.get_first_child(copy).unwrap();
        assert!(dom.iframe_navigable(child).is_none());
        assert!(dom.iframe_navigable(frame).is_some());
    }

    #[test]
    fn independent_document_does_not_create_an_iframe_navigable() {
        let mut dom = EcsDom::new();
        let active = dom.create_document_root();
        dom.activate_iframe_containers(active);
        let detached = dom.create_document_node();
        let frame = dom.create_element_with_owner(
            "iframe",
            Attributes::default(),
            dom.node_document_for_new_nodes(detached),
        );
        assert!(dom.append_child(detached, frame));
        assert_eq!(dom.iframe_navigable(frame), None);
        assert!(dom.append_child(active, frame));
        assert!(dom.iframe_navigable(frame).is_some());
    }

    #[test]
    fn shadow_frame_retains_connection_on_preserving_move_and_renews_it_on_reinsert() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        dom.activate_iframe_containers(doc);
        let owner = dom.node_document_for_new_nodes(doc);
        let host = dom.create_element_with_owner("div", Attributes::default(), owner);
        let other = dom.create_element_with_owner("div", Attributes::default(), owner);
        let frame = dom.create_element_with_owner("iframe", Attributes::default(), owner);
        let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        assert!(dom.append_child(shadow, frame));
        assert_eq!(dom.iframe_navigable(frame), None);
        assert!(dom.append_child(doc, host));
        assert!(dom.append_child(doc, other));
        assert!(dom.remove_child(shadow, frame));
        assert!(dom.append_child(shadow, frame));
        let first = dom.iframe_navigable(frame).unwrap();
        assert!(dom.move_for_slot_steps(host, other, None, |_| {}));
        assert_eq!(dom.iframe_navigable(frame), Some(first.clone()));
        assert!(dom.remove_child(other, host));
        assert_eq!(dom.iframe_navigable(frame), None);
        assert!(dom.append_child(other, host));
        assert_ne!(dom.iframe_navigable(frame).unwrap(), first);
    }
}
