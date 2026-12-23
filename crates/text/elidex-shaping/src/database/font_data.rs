//! Whole font files, held once per file, for the renderer.
//!
//! A [`Blob`] carries an id that is unique in the process, and the renderer's glyph
//! cache is keyed by it: handing out clones of one `Blob` per file keeps font
//! identity independent of addresses, which are reused once freed.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use linebender_resource_handle::{Blob, FontData};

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
    /// Filled on first use. A failed read is kept too, so it is not retried every frame.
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

    pub(super) fn get(&self, db: &fontdb::Database, id: fontdb::ID) -> Option<FontData> {
        let index = db.face(id)?.index;
        let slot = &self.slots[*self.slot_of.get(&id)?];
        let blob = slot.blob.get_or_init(|| match &slot.origin {
            Origin::Path(path) => std::fs::read(path).ok().map(Blob::from),
            Origin::Binary(data) => Some(Blob::new(Arc::clone(data))),
        });
        Some(FontData::new(blob.clone()?, index))
    }
}

#[cfg(test)]
mod tests;
