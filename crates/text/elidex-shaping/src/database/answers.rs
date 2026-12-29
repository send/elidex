//! Bounded, append-only answers to cmap questions. CSS Fonts 4 §5.3
//! distinguishes ordinary characters from base + variation selector pairs.
use rustybuzz::ttf_parser::{cmap::Format, Face};
use std::sync::atomic::{AtomicUsize, Ordering};

pub(super) const DATABASE_LIMIT: usize = 16 << 20;
const FACE_LIMIT: usize = 1 << 20;

#[derive(Default)]
pub(super) struct Answers {
    used: usize,
    summary: Option<Box<Summary>>,
    pages: Vec<Page>,
}

struct Page {
    key: u64,
    known: [u64; 4],
    present: [u64; 4],
}

struct Summary {
    pages: [u64; 68],
    last_resort: bool,
    variations: bool,
}

impl Summary {
    fn inspect(face: &Face<'_>) -> Self {
        let mut pages = [0; 68];
        let mut last_resort = None;
        let mut variations = false;
        if let Some(cmap) = face.tables().cmap {
            for table in cmap.subtables {
                variations |= matches!(table.format, Format::UnicodeVariationSequences(_));
                if table.is_unicode() {
                    let ranges = matches!(table.format, Format::ManyToOneRangeMappings(_));
                    last_resort = Some(last_resort.unwrap_or(true) && ranges);
                    table.codepoints(|cp| {
                        let page = (cp >> 8) as usize;
                        if let Some(word) = pages.get_mut(page / 64) {
                            *word |= 1 << (page % 64);
                        }
                    });
                }
            }
        }
        Self {
            pages,
            last_resort: last_resort.unwrap_or(false),
            variations,
        }
    }
}

impl Answers {
    // Charge the allocation before publishing it. No eviction: a full
    // database can still answer new questions from a checked mapping.
    fn reserve(&mut self, remaining: &AtomicUsize, bytes: usize) -> bool {
        if self.used + bytes > FACE_LIMIT
            || remaining
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                    n.checked_sub(bytes)
                })
                .is_err()
        {
            return false;
        }
        self.used += bytes;
        true
    }

    fn grow_pages(&mut self, remaining: &AtomicUsize) -> bool {
        // A reallocation can keep the old buffer alive while copying.
        // Charge the entire new buffer against both budgets before growing.
        let old = self.pages.capacity();
        let new = (old * 2).max(1);
        if !self.reserve(remaining, new * size_of::<Page>()) {
            return false;
        }
        self.pages.reserve_exact(new - self.pages.len());
        let released = old * size_of::<Page>();
        self.used -= released;
        remaining.fetch_add(released, Ordering::Relaxed);
        true
    }
}

pub(crate) struct Probe<'a, 'data> {
    pub(super) face: Option<&'a Face<'data>>,
    pub(super) cache: Option<&'a mut Answers>,
    pub(super) remaining: &'a AtomicUsize,
}

impl Probe<'_, '_> {
    pub(crate) fn retained(&self) -> bool {
        self.cache.is_none()
    }
    pub(super) fn classify(&mut self, ch: Option<char>) -> Option<bool> {
        let inspect = |summary: &Summary| {
            ch.map_or(summary.last_resort, |c| {
                let page = (c as usize) >> 8;
                summary.pages[page / 64] & (1 << (page % 64)) != 0
            })
        };
        if let Some(s) = self.cache.as_ref().and_then(|a| a.summary.as_ref()) {
            return Some(inspect(s));
        }
        let summary = Summary::inspect(self.face?);
        let answer = inspect(&summary);
        if let Some(cache) = self.cache.as_mut() {
            if cache.reserve(self.remaining, size_of::<Summary>()) {
                cache.summary = Some(Box::new(summary));
            }
        }
        Some(answer)
    }

    pub(crate) fn has(&mut self, base: char, selector: Option<char>) -> Option<bool> {
        let query = |face: &Face<'_>| match selector {
            Some(v) => face.glyph_variation_index(base, v).is_some(),
            None => face.glyph_index(base).is_some(),
        };
        let Some(cache) = self.cache.as_mut() else {
            return Some(query(self.face?));
        };
        if selector.is_some() && cache.summary.as_ref().is_some_and(|s| !s.variations) {
            return Some(false);
        }
        let key = (selector.map_or(0, |v| u64::from(v) + 1) << 16) | (u64::from(base) >> 8);
        let word = (base as usize >> 6) & 3;
        let bit = 1 << (base as usize & 63);
        let at = match cache.pages.binary_search_by_key(&key, |p| p.key) {
            Ok(at) => {
                let page = &cache.pages[at];
                if page.known[word] & bit != 0 {
                    return Some(page.present[word] & bit != 0);
                }
                at
            }
            Err(at) => {
                let face = self.face?;
                if cache.pages.len() == cache.pages.capacity() && !cache.grow_pages(self.remaining)
                {
                    return Some(query(face));
                }
                cache.pages.insert(
                    at,
                    Page {
                        key,
                        known: [0; 4],
                        present: [0; 4],
                    },
                );
                at
            }
        };
        let answer = query(self.face?);
        let page = &mut cache.pages[at];
        page.known[word] |= bit;
        if answer {
            page.present[word] |= bit;
        }
        Some(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reservations_cannot_exceed_either_limit() {
        let remaining = AtomicUsize::new(FACE_LIMIT + 1);
        let mut first = Answers::default();
        assert!(first.reserve(&remaining, FACE_LIMIT));
        assert!(!first.reserve(&remaining, 1));
        let start = std::sync::Barrier::new(2);
        let reserve = || {
            start.wait();
            Answers::default().reserve(&remaining, 1)
        };
        std::thread::scope(|scope| {
            let other = scope.spawn(reserve);
            assert_ne!(reserve(), other.join().unwrap());
        });
        assert_eq!(remaining.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn growing_pages_charges_both_buffers_until_the_old_one_is_freed() {
        let face = Face::parse(include_bytes!("../../tests/fixtures/latin.ttf"), 0).unwrap();
        let bytes = size_of::<Page>();
        for budget in [3 * bytes - 1, 3 * bytes] {
            let remaining = AtomicUsize::new(budget);
            let mut answers = Answers::default();
            let mut probe = Probe {
                face: Some(&face),
                cache: Some(&mut answers),
                remaining: &remaining,
            };
            assert_eq!(probe.has('A', None), Some(true));
            assert_eq!(probe.has('あ', None), Some(false));
            probe.face = None;
            let grew = budget == 3 * bytes;
            assert_eq!(probe.has('あ', None), grew.then_some(false));
            assert_eq!(probe.has('A', None), Some(true));
            let live = if grew { 2 * bytes } else { bytes };
            assert_eq!(answers.used, live);
            assert_eq!(remaining.load(Ordering::Relaxed), budget - live);
        }
    }

    #[test]
    fn full_cache_retains_hits_and_checks_new_pages_without_recording_them() {
        let font = include_bytes!("../../tests/fixtures/latin.ttf");
        let face = Face::parse(font, 0).unwrap();
        let remaining = AtomicUsize::new(size_of::<Page>());
        let mut answers = Answers::default();
        let mut probe = Probe {
            face: Some(&face),
            cache: Some(&mut answers),
            remaining: &remaining,
        };
        assert_eq!(probe.has('A', None), Some(true));
        assert_eq!(probe.has('あ', None), Some(false));
        assert_eq!(probe.has('A', Some('\u{fe0f}')), Some(false));
        probe.face = None;
        assert_eq!(probe.has('あ', None), None);
        assert_eq!(probe.has('A', Some('\u{fe0f}')), None);
        assert_eq!(probe.has('A', None), Some(true));
    }
}
