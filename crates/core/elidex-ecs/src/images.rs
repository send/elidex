//! Document-local image requests. Only this module changes entries and their
//! reverse edges. Layout needs no table lookup, and paint shares the ready blob.
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;
use url::Url;

use crate::{EcsDom, ElementNameQuery, Entity, ImageData, UrlEnvironment};

/// One publication. Its allocation identifies its cohort, whatever base URL
/// each source has: later sources in this batch see a failure even if it
/// arrived between submissions. A subsequent batch can retry without reviving
/// those uses.
pub struct ParsedImageBatch {
    document: Entity,
    cohort: Arc<()>,
}

impl ParsedImageBatch {
    /// Start registering a document's parsed sources.
    #[must_use]
    pub fn new(document: Entity) -> Self {
        Self {
            document,
            cohort: Arc::new(()),
        }
    }
}

/// Identity of one pending request. A retained handle keeps its allocation
/// unique even across document replacement or entity reuse in another world.
#[derive(Clone)]
pub struct ImageAttempt {
    document: Entity,
    hash: u64,
    generation: Arc<()>,
}

impl PartialEq for ImageAttempt {
    fn eq(&self, other: &Self) -> bool {
        self.matches(other)
    }
}

impl Eq for ImageAttempt {}

impl std::hash::Hash for ImageAttempt {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.generation).hash(state);
    }
}

impl ImageAttempt {
    fn matches(&self, other: &Self) -> bool {
        #[cfg(test)]
        tests::CHECKS.set(tests::CHECKS.get() + 1);
        Arc::ptr_eq(&self.generation, &other.generation)
    }
}

/// Published natural dimensions of a parsed image.
pub struct ImageRef {
    attempt: ImageAttempt,
    dimensions: Option<(u32, u32)>,
}

impl ImageRef {
    /// Missing for pending and failed images.
    #[must_use]
    pub fn dimensions(&self) -> Option<(u32, u32)> {
        self.dimensions
    }
}

mod backgrounds;
pub use backgrounds::{BackgroundChanges, BackgroundOwner};
use backgrounds::{BackgroundImages, Slot};
type Consumer = (Entity, Option<Slot>);

enum State {
    Pending,
    Ready(ImageData),
    Failed,
}

/// What an entry was registered with.
enum Source {
    /// A written reference. The entries of a document share the environment that it is
    /// resolved in, so no entry keeps an expanded copy of a long common base.
    Parsed {
        /// The batch that registered it.
        cohort: Arc<()>,
        environment: Arc<UrlEnvironment>,
        reference: String,
    },
    /// The absolute URL of a computed value.
    Computed(Arc<Url>),
}

/// A [`Source`] that is looked for in the table. Only a new entry copies it.
#[derive(Clone, Copy)]
enum NewSource<'a> {
    /// The batch, the environment and the written reference.
    Parsed(&'a Arc<()>, &'a Arc<UrlEnvironment>, &'a str),
    Computed(&'a Arc<Url>),
}

impl NewSource<'_> {
    fn to_source(self) -> Source {
        match self {
            Self::Parsed(cohort, environment, reference) => Source::Parsed {
                cohort: Arc::clone(cohort),
                environment: Arc::clone(environment),
                reference: reference.to_owned(),
            },
            Self::Computed(url) => Source::Computed(Arc::clone(url)),
        }
    }
}

impl Source {
    /// The batch of a parsed image.
    fn cohort(&self) -> Option<&Arc<()>> {
        match self {
            Self::Parsed { cohort, .. } => Some(cohort),
            Self::Computed(_) => None,
        }
    }
}

fn cohort_key(cohort: &Arc<()>, hash: u64) -> (usize, u64) {
    (Arc::as_ptr(cohort) as usize, hash)
}

struct Entry {
    attempt: ImageAttempt,
    source: Source,
    users: HashSet<Consumer>,
    state: State,
}

impl Entry {
    fn resolved(&self) -> Option<Cow<'_, Url>> {
        match &self.source {
            Source::Parsed {
                environment,
                reference,
                ..
            } => {
                let url = environment.parse(reference).ok()?;
                Some(Cow::Owned(url.into_url()))
            }
            Source::Computed(url) => Some(Cow::Borrowed(url)),
        }
    }

    fn image(&self) -> Option<&ImageData> {
        if let State::Ready(image) = &self.state {
            Some(image)
        } else {
            None
        }
    }
}

#[derive(Default)]
struct DocumentImages {
    hash: RandomState,
    released: Vec<ImageAttempt>,
    revision: u64,
    buckets: HashMap<u64, Vec<Entry>>,
    failed: HashMap<ImageAttempt, Entry>,
    // A failed parsed row is visible only within its original batch.
    cohorts: HashMap<(usize, u64), Vec<ImageAttempt>>,
}

impl DocumentImages {
    fn bind(
        &mut self,
        document: Entity,
        user: Consumer,
        source: NewSource<'_>,
        url: &Url,
        hash: u64,
    ) -> (ImageRef, bool) {
        let failed = match source {
            NewSource::Parsed(cohort, ..) => self.cohorts.get(&cohort_key(cohort, hash)),
            NewSource::Computed(_) => None,
        };
        if let Some(ids) = failed {
            if let Some(id) = ids
                .iter()
                .find(|id| self.failed[*id].resolved().as_deref() == Some(url))
            {
                self.failed.get_mut(id).unwrap().users.insert(user);
                return (
                    ImageRef {
                        attempt: id.clone(),
                        dimensions: None,
                    },
                    false,
                );
            }
        }
        let bucket = self.buckets.entry(hash).or_default();
        let found = bucket
            .iter()
            .position(|e| e.resolved().as_deref() == Some(url));
        let index = found.unwrap_or_else(|| {
            bucket.push(Entry {
                attempt: ImageAttempt {
                    document,
                    hash,
                    generation: Arc::new(()),
                },
                source: source.to_source(),
                users: HashSet::new(),
                state: State::Pending,
            });
            bucket.len() - 1
        });
        let entry = &mut bucket[index];
        entry.users.insert(user);
        (
            ImageRef {
                attempt: entry.attempt.clone(),
                dimensions: entry.image().map(|i| (i.width, i.height)),
            },
            found.is_none(),
        )
    }

    fn fail(&mut self, attempt: &ImageAttempt) {
        let bucket = self.buckets.get_mut(&attempt.hash).unwrap();
        let row = bucket.swap_remove(bucket.iter().position(|e| e.attempt == *attempt).unwrap());
        if bucket.is_empty() {
            self.buckets.remove(&attempt.hash);
        }
        if let Some(cohort) = row.source.cohort() {
            self.cohorts
                .entry(cohort_key(cohort, attempt.hash))
                .or_default()
                .push(attempt.clone());
        }
        self.failed.insert(attempt.clone(), row);
    }

    fn release(&mut self, user: Consumer, attempt: &ImageAttempt) {
        if let Some(row) = self.failed.get_mut(attempt) {
            row.users.remove(&user);
            if row.users.is_empty() {
                if let Some(cohort) = row.source.cohort() {
                    let key = cohort_key(cohort, attempt.hash);
                    if let Some(ids) = self.cohorts.get_mut(&key) {
                        ids.retain(|id| id != attempt);
                        if ids.is_empty() {
                            self.cohorts.remove(&key);
                        }
                    }
                }
                self.failed.remove(attempt);
            }
            return;
        }
        let Some(bucket) = self.buckets.get_mut(&attempt.hash) else {
            return;
        };
        bucket.retain_mut(|entry| {
            if entry.attempt.matches(attempt)
                && entry.users.remove(&user)
                && entry.users.is_empty()
                && matches!(entry.source, Source::Computed(_))
                && matches!(entry.state, State::Pending)
            {
                self.released.push(attempt.clone());
            }
            !entry.users.is_empty()
        });
        if bucket.is_empty() {
            self.buckets.remove(&attempt.hash);
        }
    }
}

/// A CSS source element. Layer numbers belong to the source, even when
/// painting the canvas or a table cell on its behalf.
#[derive(Clone, Copy)]
pub struct BackgroundSource<'a> {
    dom: &'a EcsDom,
    entity: Entity,
}

impl BackgroundSource<'_> {
    /// Resolve one layer without changing the positions of missing layers.
    #[must_use]
    pub fn image(self, index: usize) -> Option<ImageData> {
        self.dom.resolve_background(self.entity, index)
    }
}

/// One document's image completions during a finite turn.
#[derive(Default)]
pub struct ImageCompletions(Option<Entity>);

impl EcsDom {
    fn bind_image(
        &mut self,
        document: Entity,
        user: Consumer,
        source: NewSource<'_>,
        url: &Url,
    ) -> (ImageRef, bool) {
        if self.world().get::<&DocumentImages>(document).is_err() {
            self.world_mut()
                .insert_one(document, DocumentImages::default())
                .expect("live document");
        }
        let mut table = self
            .world()
            .get::<&mut DocumentImages>(document)
            .expect("document table");
        let hash = table.hash.hash_one(url);
        table.bind(document, user, source, url, hash)
    }

    /// Register a parsed source before publication, resolved in `environment`
    /// (HTML §4.8.4.3.5, step 14), which its table entry shares. Only the first
    /// consumer receives work. All equivalent sources share the same terminal state.
    ///
    /// # Errors
    /// Returns the URL parser error for an invalid reference.
    pub fn bind_parsed_image(
        &mut self,
        batch: &ParsedImageBatch,
        entity: Entity,
        environment: &Arc<UrlEnvironment>,
        source: &str,
    ) -> Result<Option<(ImageAttempt, Url)>, url::ParseError> {
        let document = batch.document;
        if self.node_document(entity) != Some(document)
            || !self.matches_element_name(entity, ElementNameQuery::Html("img"))
        {
            return Ok(None);
        }
        let url = environment
            .parse(source)
            .inspect_err(|_| self.release_parsed(entity))?
            .into_url();
        let parsed = NewSource::Parsed(&batch.cohort, environment, source);
        let (binding, new) = self.bind_image(document, (entity, None), parsed, &url);
        let work = new.then(|| (binding.attempt.clone(), url));
        self.publish_binding(entity, binding);
        Ok(work)
    }

    /// Publish a terminal result once, only to the original document and
    /// consumers still bound to this attempt.
    pub fn complete_image(&mut self, attempt: &ImageAttempt, image: Option<ImageData>) {
        self.complete_in_batch(attempt, image, &mut ImageCompletions::default());
    }

    /// Publish at most one paint revision per document in this turn.
    pub fn complete_in_batch(
        &mut self,
        attempt: &ImageAttempt,
        image: Option<ImageData>,
        batch: &mut ImageCompletions,
    ) {
        let Ok(mut table) = self.world().get::<&mut DocumentImages>(attempt.document) else {
            return;
        };
        let Some(entry) = table
            .buckets
            .get_mut(&attempt.hash)
            .and_then(|b| b.iter_mut().find(|e| e.attempt.matches(attempt)))
        else {
            return;
        };
        if !matches!(entry.state, State::Pending) {
            return;
        }
        let size = image.as_ref().map(|i| (i.width, i.height));
        entry.state = image.map_or(State::Failed, State::Ready);
        let repaint =
            entry.image().is_some() && entry.users.iter().any(|(_, layer)| layer.is_some());
        for &(entity, layer) in &entry.users {
            if layer.is_none() && self.node_document(entity) == Some(attempt.document) {
                if let Ok(mut binding) = self.world().get::<&mut ImageRef>(entity) {
                    if binding.attempt.matches(attempt) {
                        binding.dimensions = size;
                    }
                }
            }
        }
        if size.is_none() {
            table.fail(attempt);
        }
        if repaint && batch.0 != Some(attempt.document) {
            batch.0 = Some(attempt.document);
            table.revision = table.revision.wrapping_add(1);
        }
    }

    fn release_use(&mut self, user: Consumer, attempt: &ImageAttempt) {
        if let Ok(mut table) = self.world().get::<&mut DocumentImages>(attempt.document) {
            table.release(user, attempt);
        }
    }

    fn publish_binding(&mut self, entity: Entity, binding: ImageRef) {
        if let Ok(old) = self.world_mut().remove_one::<ImageRef>(entity) {
            if !old.attempt.matches(&binding.attempt) {
                self.release_use((entity, None), &old.attempt);
            }
        }
        self.world_mut()
            .insert_one(entity, binding)
            .expect("live image");
    }

    fn release_parsed(&mut self, entity: Entity) {
        if let Ok(binding) = self.world_mut().remove_one::<ImageRef>(entity) {
            self.release_use((entity, None), &binding.attempt);
        }
    }

    fn release_background(&mut self, entity: Entity) {
        if let Ok(layers) = self.world_mut().remove_one::<BackgroundImages>(entity) {
            for (slot, binding) in layers.0 {
                self.release_use((entity, Some(slot)), &binding.attempt);
            }
        }
    }

    pub(crate) fn release_images(&mut self, entity: Entity) {
        self.release_parsed(entity);
        self.release_background(entity);
        // Detached consumers can outlive their owner document.
        if let Ok(table) = self.world_mut().remove_one::<DocumentImages>(entity) {
            for entry in table
                .buckets
                .into_values()
                .flatten()
                .chain(table.failed.into_values())
            {
                for (node, layer) in entry.users {
                    if layer.is_some() {
                        self.release_background(node);
                    } else {
                        self.release_parsed(node);
                    }
                }
            }
        }
    }

    fn resolve_image(&self, user: Consumer, attempt: &ImageAttempt) -> Option<ImageData> {
        if self.node_document(user.0) != Some(attempt.document) {
            return None;
        }
        let table = self.world().get::<&DocumentImages>(attempt.document).ok()?;
        table
            .buckets
            .get(&attempt.hash)?
            .iter()
            .find(|e| e.attempt.matches(attempt) && e.users.contains(&user))?
            .image()
            .cloned()
    }

    // Ordinary boxes miss both image components. Only a direct bitmap
    // needs a tag check: an injected bitmap must never draw on an img.
    fn canvas_bitmap(&self, entity: Entity) -> Option<hecs::Ref<'_, ImageData>> {
        let bitmap = self.world().get::<&ImageData>(entity).ok()?;
        self.matches_element_name(entity, ElementNameQuery::Html("canvas"))
            .then_some(bitmap)
    }

    /// Size of a ready image or canvas, including zero-sized bitmaps.
    #[must_use]
    pub fn image_dimensions(&self, entity: Entity) -> Option<(u32, u32)> {
        if let Ok(binding) = self.world().get::<&ImageRef>(entity) {
            return (self.node_document(entity) == Some(binding.attempt.document))
                .then_some(binding.dimensions)?;
        }
        self.canvas_bitmap(entity).map(|i| (i.width, i.height))
    }

    /// Share the current pixels with the display list.
    #[must_use]
    pub fn image_for_paint(&self, entity: Entity) -> Option<ImageData> {
        if let Ok(binding) = self.world().get::<&ImageRef>(entity) {
            return self.resolve_image((entity, None), &binding.attempt);
        }
        self.canvas_bitmap(entity).map(|i| (*i).clone())
    }

    /// Select the source of a painted background.
    #[must_use]
    pub fn background_source(&self, entity: Entity) -> BackgroundSource<'_> {
        BackgroundSource { dom: self, entity }
    }
}

#[cfg(any(test, feature = "fixtures"))]
impl EcsDom {
    fn fixture_document(&mut self, entity: Entity) -> Entity {
        self.node_document(entity).unwrap_or_else(|| {
            let doc = self
                .document_root()
                .unwrap_or_else(|| self.create_document_node());
            let _ = self.set_associated_document(entity, doc);
            doc
        })
    }

    fn fixture_binding(&mut self, user: Consumer, image: &ImageData) -> (ImageRef, bool) {
        let doc = self.fixture_document(user.0);
        let url = Self::fixture_url(image);
        self.bind_image(doc, user, NewSource::Computed(&url), &url)
    }

    fn fixture_url(image: &ImageData) -> Arc<Url> {
        Arc::new(
            Url::parse(&format!(
                "https://fixture.invalid/{}/{}x{}",
                image.pixels.id(),
                image.width,
                image.height
            ))
            .unwrap(),
        )
    }

    /// Install or remove a test image using the document's actual request table.
    pub fn set_image_fixture(&mut self, entity: Entity, image: Option<ImageData>) {
        let Some(image) = image else {
            return self.release_parsed(entity);
        };
        let (binding, new) = self.fixture_binding((entity, None), &image);
        let attempt = binding.attempt.clone();
        self.publish_binding(entity, binding);
        if new {
            self.complete_image(&attempt, Some(image));
        }
    }

    /// Install a background with the same layer positions as the computed style.
    pub fn set_background_images_fixture(
        &mut self,
        entity: Entity,
        images: Vec<Option<ImageData>>,
    ) {
        let doc = self.fixture_document(entity);
        self.fixture_backgrounds(doc, entity, images);
    }
}

#[cfg(test)]
mod tests;
