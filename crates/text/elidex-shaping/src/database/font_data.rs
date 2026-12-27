//! Whole font files, held once per file, for shaping and painting.
//!
//! A [`Blob`] carries an id that is unique in the process, and the renderer's glyph
//! cache is keyed by it: handing out clones of one `Blob` per file keeps font
//! identity independent of addresses, which are reused once freed.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use linebender_resource_handle::Blob;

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
    slot_of: HashMap<fontdb::ID, usize>,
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
            slot_of.insert(face.id, slot);
        }
        Self { slot_of, slots }
    }

    fn slot(&self, db: &fontdb::Database, id: fontdb::ID) -> Option<(&Slot, u32)> {
        Some((&self.slots[*self.slot_of.get(&id)?], db.face(id)?.index))
    }

    pub(super) fn probe<R>(
        &self,
        db: &fontdb::Database,
        id: fontdb::ID,
        f: impl FnOnce(&[u8], u32) -> R,
    ) -> Option<R> {
        let (slot, index) = self.slot(db, id)?;
        match slot.blob.get() {
            Some(blob) => Some(f(blob.as_ref()?.data(), index)),
            None => {
                let read = db.with_face_data(id, f);
                if read.is_none() {
                    let _ = slot.blob.set(None);
                }
                read
            }
        }
    }

    pub(super) fn get(&self, db: &fontdb::Database, id: fontdb::ID) -> Option<(&Blob<u8>, u32)> {
        let (slot, index) = self.slot(db, id)?;
        let blob = slot.blob.get_or_init(|| match &slot.origin {
            Origin::Path(path) => std::fs::read(path).ok().map(Blob::from),
            Origin::Binary(data) => Some(Blob::new(Arc::clone(data))),
        });
        Some((blob.as_ref()?, index))
    }
}

#[cfg(test)]
mod tests;
