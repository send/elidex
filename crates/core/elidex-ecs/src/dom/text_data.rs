//! CharacterData writes, version changes and live-range notifications.

use elidex_plugin::DomString;
use hecs::Entity;

use super::{EcsDom, MutationEvent};
use crate::components::{CommentData, TextContent};

impl EcsDom {
    /// DOM child text content: join authored Text children in tree order.
    #[must_use]
    pub fn child_text_content(&self, parent: Entity) -> DomString {
        let mut units = Vec::new();
        self.extend_child_text(parent, &mut units);
        DomString::from_units(units)
    }

    fn extend_child_text(&self, parent: Entity, units: &mut impl Extend<u16>) {
        self.visit_authored_children(parent, |child| {
            #[cfg(feature = "fixtures")]
            super::TEXT_CHILDREN.with(|count| count.set(count.get() + 1));
            if let Ok(data) = self.world.get::<&TextContent>(child) {
                #[cfg(feature = "fixtures")]
                super::TEXT_UNITS.with(|count| count.set(count.get() + data.0.len()));
                units.extend(data.0.units());
            }
        });
    }

    /// Visit authored children in tree order. Once BX-3 moves generated
    /// nodes out of the tree, this becomes an ordinary child traversal.
    pub fn visit_authored_children(&self, parent: Entity, mut visit: impl FnMut(Entity)) {
        for child in self.children(parent) {
            if let Some(node) = self.authored_child(child) {
                visit(node);
            }
        }
    }

    fn authored_child(&self, child: Entity) -> Option<Entity> {
        if self.world.get::<&crate::PseudoElementMarker>(child).is_ok() {
            None
        } else {
            Some(child)
        }
    }

    /// First authored child after the anchor, starting at the front for None.
    #[must_use]
    pub fn authored_child_after(&self, parent: Entity, anchor: Option<Entity>) -> Option<Entity> {
        let mut children = self.children_iter(parent);
        if let Some(node) = anchor {
            if self.get_parent(node) != Some(parent) {
                return None;
            }
            children.next = self.get_next_sibling(node);
        }
        children.find_map(|child| self.authored_child(child))
    }

    /// Last authored child before the anchor, starting at the back for None.
    #[must_use]
    pub fn authored_child_before(&self, parent: Entity, anchor: Option<Entity>) -> Option<Entity> {
        let mut children = self.children_iter_rev(parent);
        if let Some(node) = anchor {
            if self.get_parent(node) != Some(parent) {
                return None;
            }
            children.next = self.get_prev_sibling(node);
        }
        children.find_map(|child| self.authored_child(child))
    }

    /// Replace an entire Text payload and notify live ranges of its new length.
    pub fn set_text_data(&mut self, entity: Entity, text: impl Into<DomString>) -> Option<usize> {
        self.swap_text_data(entity, text.into()).map(|(_, len)| len)
    }

    /// As [`Self::set_text_data`], retaining the previous payload by move
    /// for callers that need the pre-write value (DOM §4.10 replace data).
    pub fn swap_text_data(
        &mut self,
        entity: Entity,
        text: DomString,
    ) -> Option<(DomString, usize)> {
        let new_utf16_len = text.len();
        let old = std::mem::replace(
            &mut self.world.get::<&mut TextContent>(entity).ok()?.0,
            text,
        );
        self.rev_version_preserving_assignment(entity);
        self.dispatch_event(&MutationEvent::TextChange {
            node: entity,
            new_utf16_len,
        });
        Some((old, new_utf16_len))
    }

    /// Splice a Text or CDATASection payload at a UTF-16 boundary.
    pub fn replace_text_data(
        &mut self,
        entity: Entity,
        offset: usize,
        count: usize,
        replacement: &DomString,
    ) -> Option<usize> {
        let mut text = self.world.get::<&mut TextContent>(entity).ok()?;
        let removed = text.0.replace(offset, count, replacement)?;
        let new_len = text.0.len();
        drop(text);
        self.notify_data_splice(entity, offset, removed, replacement.len());
        Some(new_len)
    }

    /// Splice a Comment payload with the same range adjustment as Text.
    pub fn replace_comment_data(
        &mut self,
        entity: Entity,
        offset: usize,
        count: usize,
        replacement: &DomString,
    ) -> Option<usize> {
        let mut comment = self.world.get::<&mut CommentData>(entity).ok()?;
        let removed = comment.0.replace(offset, count, replacement)?;
        let new_len = comment.0.len();
        drop(comment);
        self.notify_data_splice(entity, offset, removed, replacement.len());
        Some(new_len)
    }

    fn notify_data_splice(
        &mut self,
        node: Entity,
        offset_utf16: usize,
        count_utf16: usize,
        new_data_len_utf16: usize,
    ) {
        self.rev_version_preserving_assignment(node);
        self.dispatch_event(&MutationEvent::ReplaceData {
            node,
            offset_utf16,
            count_utf16,
            new_data_len_utf16,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct CountUnits(usize);

    impl Extend<u16> for CountUnits {
        fn extend<T: IntoIterator<Item = u16>>(&mut self, units: T) {
            self.0 += units.into_iter().count();
        }
    }

    #[test]
    fn child_text_visits_each_unit_once_with_an_unpaired_prefix() {
        for count in [32, 64, 128] {
            let mut dom = EcsDom::new();
            let parent = dom.create_document_root();
            let mut expected = vec![0xd800];
            expected.extend(std::iter::repeat_n(65, count));
            expected.extend([0xd83d, 0xde00]);
            for &unit in &expected {
                let node = dom.create_text_ownerless_fixture(DomString::from_units(vec![unit]));
                assert!(dom.append_child(parent, node));
            }
            let mut writes = CountUnits::default();
            dom.extend_child_text(parent, &mut writes);
            assert_eq!(writes.0, count + 3);
            assert!(dom.child_text_content(parent).units().eq(expected));
        }
    }
}
