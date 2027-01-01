//! Reconcile the union of painted sites before dropping any old use.
use super::{
    Arc, DocumentImages, EcsDom, Entity, HashMap, ImageAttempt, ImageData, NewSource, Url,
};
use elidex_plugin::{
    background::{BackgroundImage, BackgroundLists},
    ComputedStyle,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Element,
    Before,
    After,
}

/// Persistent identity of a background slot across generated box replacements.
/// The originating element stays the same when table fixup moves a pseudo-element.
pub struct BackgroundOwner(Entity, Kind);

impl BackgroundOwner {
    /// Background slots belonging to the originating element's ::before.
    #[must_use]
    pub fn before(origin: Entity) -> Self {
        Self(origin, Kind::Before)
    }

    /// Background slots belonging to the originating element's ::after.
    #[must_use]
    pub fn after(origin: Entity) -> Self {
        Self(origin, Kind::After)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Slot(Kind, usize);

pub(super) struct Binding {
    url: Arc<Url>,
    visit: Arc<()>,
    source: Entity,
    pub(super) attempt: ImageAttempt,
}

#[derive(Default)]
pub(super) struct BackgroundImages(pub(super) HashMap<Slot, Binding>);

/// Work for the owner of this document's transport.
#[derive(Default)]
pub struct BackgroundChanges {
    /// Rebuild the selecting list when bindings moved or changed under it.
    pub repaint: bool,
    /// Attempts whose final consumer left before completion.
    pub released: Vec<ImageAttempt>,
    /// First requests only, in selection order.
    pub pending: Vec<(ImageAttempt, Arc<Url>)>,
}

struct Demand {
    origin: Entity,
    source: Entity,
    slot: Slot,
    url: Arc<Url>,
    #[cfg(any(test, feature = "fixtures"))]
    pixels: Option<ImageData>,
}

type Key = (Entity, Slot);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Visited {
    Source(Entity, Kind),
    Layer(Entity, Slot),
}

// The last verified layer is local to this read of the computed styles.
// Both allocations stay alive, including while a generated box is replaced.
struct Verified {
    lists: Arc<BackgroundLists>,
    index: usize,
    url: Arc<Url>,
}

impl Verified {
    fn matches(&self, lists: &Arc<BackgroundLists>, index: usize, url: &Arc<Url>) -> bool {
        self.index == index && Arc::ptr_eq(&self.lists, lists) && Arc::ptr_eq(&self.url, url)
    }
}

impl EcsDom {
    /// Mirror the marker and owner installed together by style generation.
    ///
    /// # Panics
    /// Panics if the generated node no longer exists.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn mark_pseudo_element(
        &mut self,
        node: Entity,
        origin: Entity,
        side: crate::PseudoElementMarker,
    ) {
        let owner = match side {
            crate::PseudoElementMarker::Before => BackgroundOwner::before(origin),
            crate::PseudoElementMarker::After => BackgroundOwner::after(origin),
        };
        self.edit_slot_topology_fixture(node, |world| {
            world
                .insert(node, (side, owner))
                .expect("live pseudo-element");
        });
    }

    /// The element recorded at generation, independent of the current box parent.
    #[must_use]
    pub fn pseudo_origin(&self, node: Entity) -> Option<Entity> {
        let owner = self.world().get::<&BackgroundOwner>(node).ok()?;
        Some(owner.0)
    }

    fn background_origin(&self, source: Entity) -> (Entity, Kind) {
        self.world()
            .get::<&BackgroundOwner>(source)
            .map_or((source, Kind::Element), |owner| (owner.0, owner.1))
    }

    pub(super) fn resolve_background(&self, source: Entity, index: usize) -> Option<ImageData> {
        let (origin, kind) = self.background_origin(source);
        let slot = Slot(kind, index);
        let layers = self.world().get::<&BackgroundImages>(origin).ok()?;
        let binding = layers.0.get(&slot)?;
        if binding.source != source || self.node_document(source) != Some(binding.attempt.document)
        {
            return None;
        }
        self.resolve_image((origin, Some(slot)), &binding.attempt)
    }

    /// Revision of document pixels needed by the screen list.
    #[must_use]
    pub fn image_paint_revision(&self, document: Entity) -> u64 {
        self.world()
            .get::<&DocumentImages>(document)
            .map_or(0, |table| table.revision)
    }

    /// Pending cancellations also need a turn when the selected list is unchanged.
    #[must_use]
    pub fn has_background_releases(&self, document: Entity) -> bool {
        self.world()
            .get::<&DocumentImages>(document)
            .is_ok_and(|table| !table.released.is_empty())
    }

    /// Replace all screen references. CSS Values 4 §§4.5.1–2: only resolved,
    /// nonempty URLs can start work. A failed join is never tried again here.
    #[must_use]
    pub fn reconcile_backgrounds(
        &mut self,
        document: Entity,
        sites: impl IntoIterator<Item = (Entity, usize)>,
    ) -> BackgroundChanges {
        self.select_background_layers(document, sites, None)
    }

    /// Update the visited slots and all layers of each fully checked source.
    /// Absence from that list does not mean the last consumer left.
    #[must_use]
    pub fn reconcile_visited_backgrounds(
        &mut self,
        document: Entity,
        sites: impl IntoIterator<Item = (Entity, usize)>,
        checked: &[Entity],
    ) -> BackgroundChanges {
        let visited = checked
            .iter()
            .map(|&source| {
                let (origin, kind) = self.background_origin(source);
                Visited::Source(origin, kind)
            })
            .collect();
        self.select_background_layers(document, sites, Some(visited))
    }

    fn select_background_layers(
        &mut self,
        document: Entity,
        sites: impl IntoIterator<Item = (Entity, usize)>,
        mut visited: Option<super::HashSet<Visited>>,
    ) -> BackgroundChanges {
        let sites = sites.into_iter();
        if sites.size_hint().1 == Some(0) && self.world().get::<&DocumentImages>(document).is_err()
        {
            return BackgroundChanges::default();
        }
        let visit = Arc::new(());
        let mut rebound = false;
        let mut demand = Vec::new();
        {
            let mut styles = self.world().query::<&ComputedStyle>();
            let view = styles.view();
            let mut parsed = HashMap::new();
            let mut verified: Option<Verified> = None;
            let mut changed = super::HashSet::new();
            for (source, index) in sites {
                let (origin, kind) = self.background_origin(source);
                let slot = Slot(kind, index);
                if self.node_document(source) != Some(document)
                    || self.node_document(origin) != Some(document)
                    || changed.contains(&(origin, slot))
                {
                    continue;
                }
                if let Some(keys) = &mut visited {
                    keys.insert(Visited::Layer(origin, slot));
                }
                let Some(style) = view.get(source) else {
                    continue;
                };
                let Some(lists) = &style.background_lists else {
                    continue;
                };
                let Some(BackgroundImage::Url(value)) = lists.images.values().get(index) else {
                    continue;
                };
                if self.keep_background((origin, slot), source, &visit, &mut rebound, |url| {
                    if verified
                        .as_ref()
                        .is_some_and(|known| known.matches(lists, index, url))
                    {
                        return true;
                    }
                    if url.as_str() != value {
                        return false;
                    }
                    if value.starts_with("data:") {
                        verified = Some(Verified {
                            lists: lists.clone(),
                            index,
                            url: url.clone(),
                        });
                    }
                    true
                }) {
                    continue;
                }
                let url = if let Some(last) = verified
                    .as_ref()
                    .filter(|last| last.index == index && Arc::ptr_eq(&last.lists, lists))
                {
                    last.url.clone()
                } else {
                    let Some(url) = parsed
                        .entry(value.as_str())
                        .or_insert_with(|| Url::parse(value).ok().map(Arc::new))
                    else {
                        continue;
                    };
                    if url.as_str() == value {
                        verified = Some(Verified {
                            lists: lists.clone(),
                            index,
                            url: url.clone(),
                        });
                    } else if self.keep_background(
                        (origin, slot),
                        source,
                        &visit,
                        &mut rebound,
                        |old| old.as_ref() == url.as_ref(),
                    ) {
                        continue;
                    }
                    url.clone()
                };
                changed.insert((origin, slot));
                demand.push(Demand {
                    origin,
                    source,
                    slot,
                    url,
                    #[cfg(any(test, feature = "fixtures"))]
                    pixels: None,
                });
            }
        }
        let mut changes =
            self.replace_backgrounds(document, demand, None, &visit, visited.as_ref());
        changes.repaint |= rebound;
        changes
    }

    // A fresh token also distinguishes a traversal abandoned by an unwinding
    // iterator. Never detach a row while looking up its replacement.
    fn keep_background(
        &self,
        (origin, slot): Key,
        source: Entity,
        visit: &Arc<()>,
        rebound: &mut bool,
        matches: impl FnOnce(&Arc<Url>) -> bool,
    ) -> bool {
        let Ok(mut layers) = self.world().get::<&mut BackgroundImages>(origin) else {
            return false;
        };
        let Some(binding) = layers.0.get_mut(&slot) else {
            return false;
        };
        if Arc::ptr_eq(&binding.visit, visit) {
            return true;
        }
        if !matches(&binding.url) {
            return false;
        }
        binding.visit = Arc::clone(visit);
        *rebound |= binding.source != source;
        binding.source = source;
        true
    }

    fn move_background(&self, user: super::Consumer, attempt: &ImageAttempt) {
        let mut table = self
            .world()
            .get::<&mut DocumentImages>(attempt.document)
            .expect("live document");
        if let Some(entry) = table.failed.get_mut(attempt) {
            entry.users.insert(user);
            return;
        }
        let entry = table
            .buckets
            .get_mut(&attempt.hash)
            .and_then(|bucket| bucket.iter_mut().find(|e| e.attempt.matches(attempt)))
            .expect("live use");
        entry.users.insert(user);
    }

    fn install_background(&mut self, origin: Entity, slot: Slot, binding: Binding) {
        if let Ok(mut layers) = self.world().get::<&mut BackgroundImages>(origin) {
            layers.0.insert(slot, binding);
            return;
        }
        let mut layers = BackgroundImages::default();
        layers.0.insert(slot, binding);
        self.world_mut()
            .insert_one(origin, layers)
            .expect("live origin");
    }

    fn replace_backgrounds(
        &mut self,
        document: Entity,
        demand: Vec<Demand>,
        only: Option<(Entity, Kind)>,
        visit: &Arc<()>,
        visited: Option<&super::HashSet<Visited>>,
    ) -> BackgroundChanges {
        let mut changes = BackgroundChanges::default();
        // Exact matches are already marked. Pair the others one-to-one
        // before removing any users so a move cannot restart a request.
        let mut old = Vec::new();
        let mut moved = HashMap::<_, HashMap<_, Vec<_>>>::new();
        for (origin, layers) in &mut self.world().query::<(Entity, &BackgroundImages)>() {
            for (&slot, binding) in &layers.0 {
                if binding.attempt.document != document
                    || Arc::ptr_eq(&binding.visit, visit)
                    || visited.is_some_and(|keys| {
                        !keys.contains(&Visited::Source(origin, slot.0))
                            && !keys.contains(&Visited::Layer(origin, slot))
                    })
                    || only.is_some_and(|key| key != (origin, slot.0))
                {
                    continue;
                }
                old.push(((origin, slot), binding.attempt.clone()));
                moved
                    .entry((origin, slot.0))
                    .or_default()
                    .entry(binding.url.clone())
                    .or_default()
                    .push((slot.1, binding.attempt.clone()));
            }
        }
        for list in moved.values_mut().flat_map(HashMap::values_mut) {
            list.sort_unstable_by_key(|(i, _)| std::cmp::Reverse(*i));
        }
        changes.repaint = !old.is_empty();
        // Consecutive users of a shared computed list need only one URL hash.
        let mut last: Option<(Arc<Url>, ImageAttempt)> = None;
        for item in demand {
            let Demand {
                origin,
                slot,
                source,
                url,
                ..
            } = item;
            let user = (origin, Some(slot));
            let prior = moved
                .get_mut(&(origin, slot.0))
                .and_then(|urls| urls.get_mut(&url))
                .and_then(Vec::pop)
                .map(|(_, id)| id)
                .or_else(|| {
                    last.as_ref()
                        .filter(|(key, _)| Arc::ptr_eq(key, &url))
                        .map(|(_, id)| id.clone())
                });
            let attempt = if let Some(attempt) = prior {
                self.move_background(user, &attempt);
                attempt
            } else {
                let (binding, new) =
                    self.bind_image(document, user, NewSource::Computed(&url), &url);
                changes.repaint |= binding.dimensions.is_some();
                if new {
                    changes.pending.push((binding.attempt.clone(), url.clone()));
                }
                last = Some((url.clone(), binding.attempt.clone()));
                binding.attempt
            };
            #[cfg(any(test, feature = "fixtures"))]
            if let Some(pixels) = item.pixels {
                self.complete_image(&attempt, Some(pixels));
            }
            let binding = Binding {
                source,
                attempt,
                url,
                visit: visit.clone(),
            };
            self.install_background(origin, slot, binding);
        }
        for ((origin, slot), attempt) in old {
            let empty = {
                let mut layers = self
                    .world()
                    .get::<&mut BackgroundImages>(origin)
                    .expect("live origin");
                if layers
                    .0
                    .get(&slot)
                    .is_some_and(|b| b.attempt.matches(&attempt))
                {
                    layers.0.remove(&slot);
                }
                layers.0.is_empty()
            };
            if empty {
                let _ = self.world_mut().remove_one::<BackgroundImages>(origin);
            }
            self.release_use((origin, Some(slot)), &attempt);
        }
        if only.is_none() {
            if let Ok(mut table) = self.world().get::<&mut DocumentImages>(document) {
                changes.released = std::mem::take(&mut table.released);
            }
        }
        changes
    }

    #[cfg(any(test, feature = "fixtures"))]
    pub(super) fn fixture_backgrounds(
        &mut self,
        document: Entity,
        source: Entity,
        images: Vec<Option<ImageData>>,
    ) {
        let (origin, kind) = self.background_origin(source);
        let visit = Arc::new(());
        let demand = images
            .into_iter()
            .enumerate()
            .filter_map(|(index, pixels)| {
                let pixels = pixels?;
                let url = Self::fixture_url(&pixels);
                if self.keep_background(
                    (origin, Slot(kind, index)),
                    source,
                    &visit,
                    &mut false,
                    |old| old == &url,
                ) {
                    return None;
                }
                Some(Demand {
                    origin,
                    source,
                    slot: Slot(kind, index),
                    url,
                    pixels: Some(pixels),
                })
            })
            .collect();
        self.replace_backgrounds(document, demand, Some((origin, kind)), &visit, None);
    }
}
