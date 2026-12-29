//! Whole font files, held once per file, for shaping and painting.
//!
//! A [`Blob`] carries an id that is unique in the process, and the renderer's glyph
//! cache is keyed by it: handing out clones of one `Blob` per file keeps font
//! identity independent of addresses, which are reused once freed.

use std::collections::HashMap;
use std::path::PathBuf;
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
    static PARSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct Entry {
    file: usize,
    index: u32,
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
    /// Filled when a face of the file is selected. A failed read is kept too, of a candidate
    /// as well, so the file is not tried again and the database gives the same answer for its
    /// whole life.
    blob: OnceLock<Option<Blob<u8>>>,
}

pub(super) struct FontFiles {
    slot_of: HashMap<fontdb::ID, Entry>,
    slots: Vec<Slot>,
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
                    blob: OnceLock::new(),
                });
                slots.len() - 1
            });
            slot_of.insert(
                face.id,
                Entry {
                    file: slot,
                    index: face.index,
                    face: OnceLock::new(),
                },
            );
        }
        Self { slot_of, slots }
    }

    pub(super) fn selected(&self, id: fontdb::ID) -> Option<&Face<'_>> {
        let entry = self.slot_of.get(&id)?;
        let parsed = entry.face.get_or_init(|| {
            let (blob, index) = self.get(id)?;
            #[cfg(test)]
            PARSES.set(PARSES.get() + 1);
            ParsedFace::try_new(blob.clone(), |owner| {
                Face::from_slice(owner.data(), index).ok_or(())
            })
            .ok()
        });
        Some(parsed.as_ref()?.borrow_dependent())
    }

    // An unselected candidate only needs the font tables, without
    // rustybuzz's GSUB and GPOS preprocessing or a retained file.
    pub(super) fn probe<R>(
        &self,
        db: &fontdb::Database,
        id: fontdb::ID,
        f: impl FnOnce(&rustybuzz::ttf_parser::Face<'_>) -> R,
    ) -> Option<R> {
        let entry = self.slot_of.get(&id)?;
        if let Some(parsed) = entry.face.get() {
            return Some(f(parsed.as_ref()?.borrow_dependent()));
        }
        let slot = &self.slots[entry.file];
        let inspect = |bytes: &[u8], index| {
            let face = rustybuzz::ttf_parser::Face::parse(bytes, index).ok()?;
            Some(f(&face))
        };
        if let Some(blob) = slot.blob.get() {
            return inspect(blob.as_ref()?.data(), entry.index);
        }
        #[cfg(test)]
        super::READS.with_borrow_mut(|ids| ids.push(id));
        let read = db.with_face_data(id, inspect);
        if read.is_none() {
            let _ = slot.blob.set(None);
        }
        read?
    }

    pub(super) fn get(&self, id: fontdb::ID) -> Option<(&Blob<u8>, u32)> {
        let entry = self.slot_of.get(&id)?;
        let slot = &self.slots[entry.file];
        let blob = slot.blob.get_or_init(|| match &slot.origin {
            Origin::Path(path) => {
                #[cfg(test)]
                super::READS.with_borrow_mut(|ids| ids.push(id));
                std::fs::read(path).ok().map(Blob::from)
            }
            Origin::Binary(data) => Some(Blob::new(Arc::clone(data))),
        });
        Some((blob.as_ref()?, entry.index))
    }
}

#[cfg(test)]
mod tests;
