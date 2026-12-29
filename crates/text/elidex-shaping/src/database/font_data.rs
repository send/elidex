//! Whole font files, held once per file, for shaping and painting.
//!
//! A [`Blob`] carries an id that is unique in the process, and the renderer's glyph
//! cache is keyed by it: handing out clones of one `Blob` per file keeps font
//! identity independent of addresses, which are reused once freed.

use super::answers::{Answers, Probe, DATABASE_LIMIT};
use std::collections::HashMap;
use std::fs::{File, Metadata};
use std::io::Read;
use std::path::PathBuf;
use std::sync::{atomic::AtomicUsize, Mutex};
use std::sync::{Arc, OnceLock};

use linebender_resource_handle::Blob;
use rustybuzz::Face;

self_cell::self_cell! {
    // A Blob clone shares painting's allocation. Each collection index
    // has its own layout tables, even when the file is shared.
    struct ParsedFace {
        owner: Blob<u8>,
        #[covariant]
        dependent: Face,
    }
}

#[cfg(test)]
thread_local! {
    static PARSES: std::cell::RefCell<Vec<fontdb::ID>> = const { std::cell::RefCell::new(Vec::new()) };
}

struct Entry {
    file: usize,
    index: u32,
    answers: Mutex<Answers>,
    verified: OnceLock<()>,
    face: OnceLock<Option<ParsedFace>>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum FileKey {
    Path(PathBuf),
    /// Address of a binary source, compared only while the database is being indexed.
    Binary(*const u8),
}

enum Origin {
    Path(PathBuf),
    Binary(Arc<dyn AsRef<[u8]> + Sync + Send>),
}

struct Slot {
    origin: Origin,
    cold: Mutex<Option<Stamp>>,
    #[cfg(test)]
    maps: AtomicUsize,
    #[cfg(test)]
    reads: AtomicUsize,
    #[cfg(test)]
    after_read: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// Filled when a face of the file is selected. A failed read is kept too, of a candidate
    /// as well, so the file is not tried again and the database gives the same answer for its
    /// whole life.
    blob: OnceLock<Option<Blob<u8>>>,
}

pub(super) struct FontFiles {
    slot_of: HashMap<fontdb::ID, Entry>,
    slots: Vec<Slot>,
    remaining: AtomicUsize,
}

impl FontFiles {
    pub(super) fn new(db: &fontdb::Database) -> Self {
        let mut slot_of = HashMap::new();
        let mut slots = Vec::new();
        let mut by_file = HashMap::new();
        for face in db.faces() {
            // A shared mapping is read by its path: the file may be rewritten under the map.
            let (key, origin) = match &face.source {
                fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => {
                    (FileKey::Path(path.clone()), Origin::Path(path.clone()))
                }
                fontdb::Source::Binary(data) => (
                    FileKey::Binary(Arc::as_ptr(data).cast::<u8>()),
                    Origin::Binary(Arc::clone(data)),
                ),
            };
            let slot = *by_file.entry(key).or_insert_with(|| {
                slots.push(Slot {
                    origin,
                    cold: Mutex::default(),
                    #[cfg(test)]
                    maps: AtomicUsize::default(),
                    #[cfg(test)]
                    reads: AtomicUsize::default(),
                    #[cfg(test)]
                    after_read: Mutex::default(),
                    blob: OnceLock::new(),
                });
                slots.len() - 1
            });
            slot_of.insert(
                face.id,
                Entry {
                    file: slot,
                    index: face.index,
                    answers: Mutex::default(),
                    verified: OnceLock::new(),
                    face: OnceLock::new(),
                },
            );
        }
        Self {
            slot_of,
            slots,
            remaining: AtomicUsize::new(DATABASE_LIMIT),
        }
    }

    pub(super) fn selected(&self, db: &fontdb::Database, id: fontdb::ID) -> Option<&Face<'_>> {
        let entry = self.slot_of.get(&id)?;
        let slot = &self.slots[entry.file];
        if slot.blob.get().is_none() {
            let mut stamp = slot.lock_cold();
            if slot.blob.get().is_none() {
                if entry.verified.get().is_none() {
                    slot.inspect(db, id, entry, &mut stamp, |_| ())?;
                }
                let candidate = slot.read(id, stamp.as_ref());
                if let Some(blob) = &candidate {
                    rustybuzz::ttf_parser::Face::parse(blob.data(), entry.index).ok()?;
                }
                let _ = slot.blob.set(candidate);
            }
        }
        let parsed = entry.face.get_or_init(|| {
            let blob = slot.blob.get()?.as_ref()?;
            #[cfg(test)]
            PARSES.with_borrow_mut(|ids| ids.push(id));
            ParsedFace::try_new(blob.clone(), |owner| {
                Face::from_slice(owner.data(), entry.index).ok_or(())
            })
            .ok()
        });
        Some(parsed.as_ref()?.borrow_dependent())
    }

    // A cache miss repeats the question on a temporary mapping. Only
    // internal cmap lookups run here, never user callbacks or other Slots.
    pub(super) fn probe<R>(
        &self,
        db: &fontdb::Database,
        id: fontdb::ID,
        classify: bool,
        mut ask: impl FnMut(&mut Probe<'_, '_>) -> Option<R>,
    ) -> Option<R> {
        let entry = self.slot_of.get(&id)?;
        let slot = &self.slots[entry.file];
        if !classify {
            if let Some(parsed) = entry.face.get() {
                return ask(&mut Probe {
                    face: Some(parsed.as_ref()?.borrow_dependent()),
                    cache: None,
                    remaining: &self.remaining,
                });
            }
        }
        // Always Slot before answers. No cmap OnceLock initializer can
        // wait on this Slot while another thread waits for the initializer.
        let mut stamp = slot.lock_cold();
        let mut answers = entry
            .answers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut query = |face: Option<&rustybuzz::ttf_parser::Face<'_>>| {
            ask(&mut Probe {
                face,
                cache: Some(&mut answers),
                remaining: &self.remaining,
            })
        };
        if let Some(blob) = slot.blob.get() {
            let blob = blob.as_ref()?;
            if let Some(hit) = query(None) {
                return Some(hit);
            }
            let face = rustybuzz::ttf_parser::Face::parse(blob.data(), entry.index).ok()?;
            return query(Some(&face));
        }
        if let Some(hit) = query(None) {
            return Some(hit);
        }
        slot.inspect(db, id, entry, &mut stamp, |face| query(Some(face)))?
    }

    pub(super) fn get(&self, db: &fontdb::Database, id: fontdb::ID) -> Option<(&Blob<u8>, u32)> {
        self.selected(db, id)?;
        let entry = self.slot_of.get(&id)?;
        Some((self.slots[entry.file].blob.get()?.as_ref()?, entry.index))
    }
}

// Elidex policy: identity is the stamp, not byte equality. Coarse mtimes
// can hide same-size writes within a second. A temporary path replacement
// between observations or truncation during fontdb's mmap is not covered
// (#11-font-rewrite-keeping-stamp-not-detected).
#[derive(PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: std::time::SystemTime,
    #[cfg(unix)]
    number: (u64, u64),
}
impl Stamp {
    fn new(meta: &Metadata) -> std::io::Result<Self> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Ok(Self {
            len: meta.len(),
            modified: meta.modified()?,
            #[cfg(unix)]
            number: (meta.dev(), meta.ino()),
        })
    }
}
impl Slot {
    fn lock_cold(&self) -> std::sync::MutexGuard<'_, Option<Stamp>> {
        self.cold.lock().unwrap_or_else(|poisoned| {
            // An interrupted inspection may have written answers before
            // validating the stamp. Disable the whole collection unless
            // an immutable file was already published.
            let _ = self.blob.set(None);
            poisoned.into_inner()
        })
    }

    fn stamp(&self) -> std::io::Result<Option<Stamp>> {
        match &self.origin {
            Origin::Path(path) => Stamp::new(&path.metadata()?).map(Some),
            Origin::Binary(_) => Ok(None),
        }
    }

    fn inspect<R>(
        &self,
        db: &fontdb::Database,
        id: fontdb::ID,
        entry: &Entry,
        stamp: &mut Option<Stamp>,
        f: impl FnOnce(&rustybuzz::ttf_parser::Face<'_>) -> R,
    ) -> Option<R> {
        let checked = || {
            let before = self.stamp().ok()?;
            if stamp.is_some() && *stamp != before {
                return None;
            }
            #[cfg(test)]
            {
                super::READS.with_borrow_mut(|ids| ids.push(id));
                if matches!(self.origin, Origin::Path(_)) {
                    self.maps.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            }
            let result = db.with_face_data(id, |bytes, index| {
                rustybuzz::ttf_parser::Face::parse(bytes, index)
                    .ok()
                    .map(|face| f(&face))
            })?;
            (self.stamp().ok()? == before).then_some((before, result))
        };
        let Some((before, result)) = checked() else {
            let _ = self.blob.set(None);
            return None;
        };
        // A malformed index alone does not freeze a file or an empty cmap.
        let result = result?;
        *stamp = before;
        let _ = entry.verified.set(());
        Some(result)
    }

    fn read(&self, id: fontdb::ID, stamp: Option<&Stamp>) -> Option<Blob<u8>> {
        #[cfg(not(test))]
        let _ = id;
        match &self.origin {
            Origin::Path(path) => {
                let expected = stamp?;
                if self.stamp().ok()?.as_ref() != Some(expected) {
                    return None;
                }
                let mut file = File::open(path).ok()?;
                if Stamp::new(&file.metadata().ok()?).ok()? != *expected {
                    return None;
                }
                #[cfg(test)]
                {
                    super::READS.with_borrow_mut(|ids| ids.push(id));
                    self.reads
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                let mut bytes = Vec::new();
                bytes
                    .try_reserve_exact(usize::try_from(expected.len).ok()?)
                    .ok()?;
                file.read_to_end(&mut bytes).ok()?;
                #[cfg(test)]
                if let Some(change) = self.after_read.lock().unwrap().take() {
                    change();
                }
                (bytes.len() as u64 == expected.len
                    && Stamp::new(&file.metadata().ok()?).ok()? == *expected
                    && self.stamp().ok()?.as_ref() == Some(expected))
                .then(|| Blob::from(bytes))
            }
            Origin::Binary(data) => Some(Blob::new(Arc::clone(data))),
        }
    }
}

#[cfg(test)]
mod tests;
