//! CSS Fonts 4 §§5.1–5.2. Resolve a family to a face before asking about glyphs.
use caseless::Caseless;
use fontdb::{Database, FaceInfo, Family, Source, Style, ID};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};

type InstalledCache = Mutex<HashMap<(u16, Style), Arc<[ID]>>>;

type Families = BTreeMap<String, Vec<ID>>;

pub(super) struct Index {
    names: Families,
    primary: Families,
    installed: InstalledCache,
}

fn fold(name: &str) -> String {
    name.chars().default_case_fold().collect()
}

fn source_order(a: &Source, b: &Source) -> std::cmp::Ordering {
    match (a, b) {
        (Source::Binary(x), Source::Binary(y)) => x.as_ref().as_ref().cmp(y.as_ref().as_ref()),
        (Source::Binary(_), _) => std::cmp::Ordering::Less,
        (_, Source::Binary(_)) => std::cmp::Ordering::Greater,
        (
            Source::File(x) | Source::SharedFile(x, _),
            Source::File(y) | Source::SharedFile(y, _),
        ) => x.cmp(y),
    }
}

// The supported request has normal width and no explicit oblique angle.
fn rank(face: &FaceInfo, weight: u16, style: Style) -> (u16, u8, u8, u16) {
    let width = face.stretch.to_number();
    let width_rank = if width <= 5 { 5 - width } else { width };
    let style_rank = match (style, face.style) {
        (a, b) if a == b => 0,
        (Style::Normal | Style::Italic, Style::Oblique) | (Style::Oblique, Style::Italic) => 1,
        _ => 2,
    };
    let w = face.weight.0;
    let tier = if weight < 400 {
        u8::from(w > weight)
    } else if weight > 500 {
        u8::from(w < weight)
    } else if w > 500 {
        2
    } else {
        u8::from(w < weight)
    };
    (width_rank, style_rank, tier, w.abs_diff(weight))
}

fn choose(db: &Database, ids: &[ID], weight: u16, style: Style) -> Option<ID> {
    ids.iter()
        .filter_map(|id| db.face(*id))
        .min_by(|a, b| {
            rank(a, weight, style)
                .cmp(&rank(b, weight, style))
                .then_with(|| a.post_script_name.cmp(&b.post_script_name))
                .then_with(|| source_order(&a.source, &b.source))
                .then_with(|| a.index.cmp(&b.index))
        })
        .map(|face| face.id)
}

impl Index {
    pub(super) fn new(db: &Database) -> Self {
        let mut names = Families::new();
        let mut primary = Families::new();
        for face in db.faces() {
            if let Some((name, _)) = face.families.first() {
                primary.entry(fold(name)).or_default().push(face.id);
            }
            for (name, _) in &face.families {
                names.entry(fold(name)).or_default().push(face.id);
            }
        }
        Self {
            names,
            primary,
            installed: Mutex::default(),
        }
    }

    pub(crate) fn generic(name: &str) -> Option<Family<'static>> {
        match fold(name).as_str() {
            "serif" => Some(Family::Serif),
            "sans-serif" => Some(Family::SansSerif),
            "monospace" => Some(Family::Monospace),
            "cursive" => Some(Family::Cursive),
            "fantasy" => Some(Family::Fantasy),
            _ => None,
        }
    }

    pub(super) fn family(
        &self,
        db: &Database,
        name: &str,
        weight: u16,
        style: Style,
    ) -> Option<ID> {
        elidex_plugin::tally::family();
        let key = Self::generic(name)
            .map_or_else(|| fold(name), |generic| fold(db.family_name(&generic)));
        choose(db, self.names.get(&key)?, weight, style)
    }
}

impl super::FontDatabase {
    pub(crate) fn is_generic(name: &str) -> bool {
        Index::generic(name).is_some()
    }
    fn installed(&self, weight: u16, style: Style) -> Arc<[ID]> {
        let key = (weight, style);
        let cache = || {
            self.index
                .installed
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        };
        if let Some(ids) = cache().get(&key) {
            return Arc::clone(ids);
        }
        let mut seen = HashSet::new();
        let ids: Arc<[ID]> = self
            .index
            .primary
            .values()
            .filter_map(|ids| choose(&self.db, ids, weight, style))
            .filter(|id| seen.insert(*id))
            .collect();
        let mut lists = cache();
        if lists.len() >= 16 {
            lists.clear();
        }
        if std::mem::size_of_val(ids.as_ref()) <= 64 * 1024 {
            lists.insert(key, Arc::clone(&ids));
        }
        ids
    }

    // Classifications are reused while the database has room for them.
    // A hit is conservative and still needs exact cmap matching.
    pub(crate) fn may_cover(&self, id: ID, c: char) -> bool {
        self.files
            .probe(&self.db, id, true, |probe| probe.classify(Some(c)))
            .unwrap_or(false)
    }

    /// The installed faces, with the last-resort fonts at the end and marked `true`.
    ///
    /// Such a font claims every character and draws a placeholder, so it is no match
    /// for CSS Fonts 4 §5.2 step 7. Step 8, for a character no font has, allows its
    /// placeholder or a missing glyph. The first available font supplies the missing
    /// glyph, so a last-resort font is needed only if there is no other font.
    pub(crate) fn fallback_order(
        &self,
        weight: u16,
        style: Style,
    ) -> impl Iterator<Item = (ID, bool)> + '_ {
        let installed = self.installed(weight, style);
        [false, true].into_iter().flat_map(move |last_resort| {
            let installed = Arc::clone(&installed);
            (0..installed.len())
                .map(move |at| installed[at])
                .filter(move |id| self.is_last_resort(*id) == Some(last_resort))
                .map(move |id| (id, last_resort))
        })
    }

    /// Whether the face is a last-resort font: its Unicode cmap has only format 13
    /// subtables, which map whole ranges of characters to one placeholder glyph.
    fn is_last_resort(&self, id: ID) -> Option<bool> {
        self.files
            .probe(&self.db, id, true, |probe| probe.classify(None))
    }
}
