//! Connected iframe navigables (HTML §4.8.5 post-connection and removing steps).

use super::EcsDom;
use crate::{Entity, TemplateContentsWalk};

#[derive(Default)]
pub(super) struct IframeConnection(Option<u64>);

impl EcsDom {
    /// Identity of this container's current connection. Ordinary reconnection
    /// creates a new navigable even when the element and its URL are unchanged.
    #[must_use]
    pub fn iframe_incarnation(&self, entity: Entity) -> Option<u64> {
        self.world
            .get::<&IframeConnection>(entity)
            .ok()
            .and_then(|connection| connection.0)
    }

    fn document_is_root_of_connection(&self, mut node: Entity) -> bool {
        loop {
            if let Some(parent) = self.get_parent(node) {
                node = parent;
            } else if let Ok(shadow) = self.world.get::<&crate::ShadowRoot>(node) {
                node = shadow.host;
            } else {
                return self
                    .world
                    .get::<&crate::NodeKind>(node)
                    .is_ok_and(|kind| matches!(*kind, crate::NodeKind::Document));
            }
        }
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
                connection.0 = connected.then_some(self.link_revision);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Attributes, ShadowRootMode};

    #[test]
    fn shadow_frame_retains_connection_on_preserving_move_and_renews_it_on_reinsert() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let owner = dom.node_document_for_new_nodes(doc);
        let host = dom.create_element_with_owner("div", Attributes::default(), owner);
        let other = dom.create_element_with_owner("div", Attributes::default(), owner);
        let frame = dom.create_element_with_owner("iframe", Attributes::default(), owner);
        let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        assert!(dom.append_child(shadow, frame));
        assert_eq!(dom.iframe_incarnation(frame), None);
        assert!(dom.append_child(doc, host));
        assert!(dom.append_child(doc, other));
        assert!(dom.remove_child(shadow, frame));
        assert!(dom.append_child(shadow, frame));
        let first = dom.iframe_incarnation(frame).unwrap();
        assert!(dom.move_for_slot_steps(host, other, None, |_| {}));
        assert_eq!(dom.iframe_incarnation(frame), Some(first));
        assert!(dom.remove_child(other, host));
        assert_eq!(dom.iframe_incarnation(frame), None);
        assert!(dom.append_child(other, host));
        assert_ne!(dom.iframe_incarnation(frame).unwrap(), first);
    }
}
