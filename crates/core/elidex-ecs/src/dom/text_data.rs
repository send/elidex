//! CharacterData writes, version changes and live-range notifications.

use elidex_plugin::DomString;
use hecs::Entity;

use super::{EcsDom, MutationEvent};
use crate::components::{CommentData, TextContent};

impl EcsDom {
    /// DOM child text content: join authored Text children in tree order.
    #[must_use]
    pub fn child_text_content(&self, parent: Entity) -> DomString {
        let mut text = DomString::default();
        for child in self.child_list_uncapped(parent) {
            if self.world.get::<&crate::PseudoElementMarker>(child).is_ok() {
                continue;
            }
            if let Ok(data) = self.world.get::<&TextContent>(child) {
                text.push(&data.0);
            }
        }
        text
    }

    /// Replace an entire Text payload and notify live ranges of its new length.
    pub fn set_text_data(&mut self, entity: Entity, text: impl Into<DomString>) -> Option<usize> {
        let text = text.into();
        let new_utf16_len = text.len();
        self.world.get::<&mut TextContent>(entity).ok()?.0 = text;
        self.rev_version_preserving_assignment(entity);
        self.dispatch_event(&MutationEvent::TextChange {
            node: entity,
            new_utf16_len,
        });
        Some(new_utf16_len)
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
