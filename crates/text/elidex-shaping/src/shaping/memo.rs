//! Reuse the unadjusted glyphs of a selected span within one document.

use super::{shape_span, ShapedGlyph, ShapedText};
use crate::{FontDatabase, FontId};
use rustybuzz::{Direction, Face};
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
#[cfg(any(test, feature = "fixtures"))]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const LIMIT: usize = 4 * 1024 * 1024;
const SLOTS: usize = LIMIT / 1024;

// All spans include their full joining context. Bound repeated scans of
// alternating fonts independently of the maximum size of a stored entry.
const MAX_SCANS: usize = 8;

pub(crate) struct SelectedFace<'a> {
    id: FontId,
    face: Face<'a>,
    memo: Option<&'a Memo>,
}

impl<'a> SelectedFace<'a> {
    pub(crate) fn new(db: &'a FontDatabase, id: FontId, len: usize, spans: usize) -> Option<Self> {
        let memo = db.shapes.as_ref().filter(|_| {
            spans <= MAX_SCANS
                && len
                    .checked_mul(spans)
                    .is_some_and(|n| n <= LIMIT - OVERHEAD)
        });
        Some(Self {
            id,
            face: db.face(id)?.clone(),
            memo,
        })
    }

    pub(crate) fn id(&self) -> FontId {
        self.id
    }

    pub(crate) fn face(&self) -> &Face<'a> {
        &self.face
    }

    pub(crate) fn shape(
        &mut self,
        size: f32,
        text: &str,
        vertical: bool,
        context: Option<(Direction, &str, &str)>,
    ) -> Option<ShapedText> {
        let key = Key {
            id: self.id,
            size: size.to_bits(),
            text,
            vertical,
            context,
        };
        let mut compute = || {
            elidex_plugin::tally::shaper_ran();
            shape_span(&mut self.face, key)
        };
        let shaped = if let Some(memo) = self.memo {
            memo.get_or_shape(key, compute)
        } else {
            elidex_plugin::tally::shaper_without_table();
            compute()
        }?;
        let around = context.map_or(0, |(_, before, after)| before.len() + after.len());
        elidex_plugin::tally::shaper_asked(key, text.len() + around, shaped.glyphs.len());
        Some(shaped)
    }
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub(super) struct Key<'a> {
    pub(super) id: FontId,
    pub(super) size: u32,
    pub(super) text: &'a str,
    pub(super) vertical: bool,
    pub(super) context: Option<(Direction, &'a str, &'a str)>,
}

struct Entry {
    id: FontId,
    size: u32,
    text: Box<str>,
    vertical: bool,
    context: Option<(Direction, Box<str>, Box<str>)>,
    glyphs: Box<[ShapedGlyph]>,
    total: f32,
    charge: usize,
}

impl Entry {
    fn key(&self) -> Key<'_> {
        Key {
            id: self.id,
            size: self.size,
            text: &self.text,
            vertical: self.vertical,
            context: self
                .context
                .as_ref()
                .map(|(dir, pre, post)| (*dir, pre.as_ref(), post.as_ref())),
        }
    }
}

type Slot = Option<Arc<Entry>>;
const ARRAY: usize = SLOTS * size_of::<Slot>();
// Arc's strong and weak counts, followed by the aligned entry.
const FIXED: usize = size_of::<[usize; 2]>() + size_of::<Entry>();
const OVERHEAD: usize = ARRAY + FIXED;

impl Key<'_> {
    fn charge(self, glyphs: usize) -> Option<usize> {
        let (pre, post) = self.context.map_or(("", ""), |(_, pre, post)| (pre, post));
        FIXED
            .checked_add(self.text.len())?
            .checked_add(pre.len())?
            .checked_add(post.len())?
            .checked_add(glyphs.checked_mul(size_of::<ShapedGlyph>())?)
    }
}

#[derive(Default)]
struct Table {
    slots: Box<[Slot]>,
    bytes: usize,
}

impl Table {
    fn find(&self, i: usize, key: Key<'_>) -> Option<&Arc<Entry>> {
        self.slots
            .get(i)?
            .as_ref()
            .filter(|entry| entry.key() == key)
    }

    fn insert(&mut self, i: usize, entry: Arc<Entry>, limit: usize) -> (Slot, Box<[Slot]>) {
        if self.find(i, entry.key()).is_some() {
            return (Some(entry), Box::default());
        }
        if self.slots.is_empty() {
            self.slots = vec![None; SLOTS].into_boxed_slice();
            self.bytes = ARRAY;
        }
        let old = self.slots[i].take();
        if let Some(previous) = &old {
            self.bytes -= previous.charge;
        }
        let cleared = if entry.charge > limit - self.bytes {
            self.bytes = ARRAY;
            std::mem::replace(&mut self.slots, vec![None; SLOTS].into_boxed_slice())
        } else {
            Box::default()
        };
        self.bytes += entry.charge;
        self.slots[i] = Some(entry);
        elidex_plugin::tally::shaper_held(self.bytes, old.is_some(), !cleared.is_empty());
        (old, cleared)
    }
}

pub(crate) struct Memo {
    hash: RandomState,
    table: Mutex<Option<Table>>,
    #[cfg(any(test, feature = "fixtures"))]
    hits: AtomicUsize,
}

impl Default for Memo {
    fn default() -> Self {
        Self {
            hash: RandomState::new(),
            table: Mutex::new(Some(Table::default())),
            #[cfg(any(test, feature = "fixtures"))]
            hits: AtomicUsize::new(0),
        }
    }
}

impl Memo {
    #[cfg(any(test, feature = "fixtures"))]
    pub(crate) fn hits(&self) -> usize {
        self.hits.load(Ordering::Relaxed)
    }

    pub(crate) fn retire(&self) {
        let old = self
            .table
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        drop(old);
    }

    fn get_or_shape(
        &self,
        key: Key<'_>,
        compute: impl FnOnce() -> Option<ShapedText>,
    ) -> Option<ShapedText> {
        let Ok(i) = usize::try_from(self.hash.hash_one(key) % SLOTS as u64) else {
            return compute();
        };
        let hit = match self.table.lock() {
            Ok(guard) => guard.as_ref().map(|table| table.find(i, key).cloned()),
            Err(_) => None,
        };
        let Some(hit) = hit else {
            return compute();
        };
        if let Some(entry) = hit {
            #[cfg(any(test, feature = "fixtures"))]
            self.hits.fetch_add(1, Ordering::Relaxed);
            return Some(ShapedText {
                glyphs: entry.glyphs.to_vec(),
                total_advance: entry.total,
            });
        }

        let result = compute()?;
        if let Some(charge) = key
            .charge(result.glyphs.len())
            .filter(|&n| n <= LIMIT - ARRAY)
        {
            let Key {
                id,
                size,
                text,
                vertical,
                context,
            } = key;
            let entry = Arc::new(Entry {
                id,
                size,
                text: text.into(),
                vertical,
                context: context.map(|(dir, pre, post)| (dir, pre.into(), post.into())),
                glyphs: result.glyphs.as_slice().into(),
                total: result.total_advance,
                charge,
            });
            if let Ok(mut guard) = self.table.lock() {
                if let Some(table) = guard.as_mut() {
                    let discarded = table.insert(i, entry, LIMIT);
                    drop(guard);
                    drop(discarded);
                }
            }
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests;
