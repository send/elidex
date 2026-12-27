//! What a tab shows: the page's display list and the lists of its frames.

use std::collections::HashMap;
use std::sync::Arc;

use elidex_plugin::NavigableId;

use crate::display_list::DisplayList;

/// The page's display list and the table that its
/// [`DisplayItem::Frame`](crate::DisplayItem::Frame) items refer to.
#[derive(Clone, Debug, Default)]
pub struct Picture {
    page: Arc<DisplayList>,
    frames: HashMap<NavigableId, Arc<DisplayList>>,
}

/// What changed in a [`Picture`]. It is applied as a whole.
#[derive(Clone, Debug, Default)]
pub struct PictureUpdate {
    /// The page's list, if it is a new one.
    pub page: Option<Arc<DisplayList>>,
    /// The changes of the frames, oldest first.
    pub frames: Vec<(NavigableId, FrameChange)>,
}

/// A change of what one navigable shows.
#[derive(Clone, Debug)]
pub enum FrameChange {
    /// Its active document has this list.
    Shows(Arc<DisplayList>),
    /// The document that it showed was unloaded or destroyed.
    Ended,
}

impl Picture {
    /// A picture of a page, with no list for any frame.
    #[must_use]
    pub fn new(page: Arc<DisplayList>) -> Self {
        Self {
            page,
            frames: HashMap::new(),
        }
    }

    /// The page's list.
    #[must_use]
    pub fn page(&self) -> &Arc<DisplayList> {
        &self.page
    }

    /// The list of a frame, if it has one.
    #[must_use]
    pub fn frame(&self, navigable: &NavigableId) -> Option<&Arc<DisplayList>> {
        self.frames.get(navigable)
    }

    /// Take over an update. A part that it leaves out stays as it is. The end of a frame
    /// without a list changes nothing.
    pub fn apply(&mut self, update: PictureUpdate) {
        if let Some(page) = update.page {
            self.page = page;
        }
        for (navigable, change) in update.frames {
            match change {
                FrameChange::Shows(list) => {
                    self.frames.insert(navigable, list);
                }
                FrameChange::Ended => {
                    self.frames.remove(&navigable);
                }
            }
        }
    }
}

impl PictureUpdate {
    /// Whether nothing changed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.page.is_none() && self.frames.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_leaves_what_it_does_not_name() {
        let [page, first, second] = std::array::from_fn(|_| Arc::new(DisplayList::default()));
        let (a, b) = (NavigableId::fresh(), NavigableId::fresh());
        let mut picture = Picture::default();
        picture.apply(PictureUpdate {
            page: Some(Arc::clone(&page)),
            frames: vec![
                (a.clone(), FrameChange::Shows(Arc::clone(&first))),
                (b.clone(), FrameChange::Ended),
            ],
        });
        assert!(Arc::ptr_eq(picture.page(), &page));
        assert!(Arc::ptr_eq(picture.frame(&a).unwrap(), &first));
        assert!(picture.frame(&b).is_none());

        // In order: the last change of an id holds.
        picture.apply(PictureUpdate {
            page: None,
            frames: vec![
                (a.clone(), FrameChange::Ended),
                (a.clone(), FrameChange::Shows(Arc::clone(&second))),
            ],
        });
        assert!(Arc::ptr_eq(picture.page(), &page));
        assert!(Arc::ptr_eq(picture.frame(&a).unwrap(), &second));

        picture.apply(PictureUpdate {
            page: None,
            frames: vec![(a.clone(), FrameChange::Ended)],
        });
        assert!(picture.frame(&a).is_none());
    }
}
