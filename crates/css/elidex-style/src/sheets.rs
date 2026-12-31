//! CSSOM §6.2. Collect sheets in physical tree order and parse each owner
//! independently. A style element can move between document and shadow
//! scopes, which use different parsers even without a custom registry.
use elidex_css::{Origin, Stylesheet};
use elidex_ecs::{EcsDom, Entity, LinkStylesheet};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Document,
    Shadow,
}

/// Divergence-version of a stylesheet owner's source. `<link>` (with a
/// `LinkStylesheet` component) uses the component's monotonic counter;
/// `<style>` uses its subtree `EcsDom::inclusive_descendants_version`.
/// Cascade invalidation includes attributes. CSSOM tracks child edits separately.
#[must_use]
pub fn sheet_version(sheet_entity: Entity, dom: &EcsDom) -> u64 {
    dom.world()
        .get::<&LinkStylesheet>(sheet_entity)
        .map_or_else(
            |_| dom.inclusive_descendants_version(sheet_entity),
            |link| link.version,
        )
}

/// A link can start at the same version after component replacement.
/// Style owners use their caller-specific version and have no link source.
#[must_use]
pub fn same_source(
    old_version: u64,
    old: Option<&Arc<str>>,
    version: u64,
    source: Option<&Arc<str>>,
) -> bool {
    old_version == version && old.map(Arc::as_ptr) == source.map(Arc::as_ptr)
}

/// Apply `parse` to `owner`'s raw stylesheet source: `<link>` lends its
/// `LinkStylesheet` component text in place (no clone — the component can be a
/// large external sheet); `<style>` collects its child text content (CSSOM §6.3
/// associated style sheet vs `<style>` text node). The single owner-source
/// branch, shared by the CSSOM session cache and the cascade re-collection
/// (`collect_document_stylesheets`).
///
/// The re-collection injects the shell's compat/registry parser through this
/// seam (S5-6 §4.2 dependency-injection ruling) so vendor-prefix normalisation
/// and the `transition-*`/`animation-*` handler dispatch are not dropped on a
/// script CSSOM re-parse — `elidex-dom-api` stays engine/compat-agnostic (no
/// `elidex-dom-compat` dependency); the parser is a caller-supplied closure.
pub fn with_owner_source<R>(owner: Entity, dom: &EcsDom, parse: impl FnOnce(&str) -> R) -> R {
    match dom.world().get::<&LinkStylesheet>(owner) {
        Ok(link) => parse(&link.source),
        Err(_) => parse(&dom.child_text_content(owner).to_scalar()),
    }
}

/// Collect one document owner selected by the caller's tree-version cache.
/// The supplied parser may be shared across owners.
pub fn collect_document_owner(
    owner: Entity,
    dom: &mut EcsDom,
    registry: Option<&Arc<elidex_plugin::CssPropertyRegistry>>,
    parse_fn: &impl Fn(&str) -> Arc<Stylesheet>,
) -> Arc<Stylesheet> {
    collect_owner(owner, dom, Scope::Document, registry, parse_fn).0
}

/// Per-owner parsed-stylesheet cache backing
/// `collect_document_stylesheets` — derived data stamped on the owner
/// entity as an ECS component (CLAUDE.md side-store rule: per-entity,
/// `Send + Sync`, not a per-VM identity handle ⇒ component, not a
/// side map).
///
/// `version` is the owner's `sheet_version` at parse time; comparing it
/// against the live signal detects source divergence in O(1) without
/// materialising the source (the same discipline as the CSSOM cache in
/// this module's doc). The component is written through the raw,
/// non-instrumented `world_mut().insert_one` seam (the derived-data
/// precedent: the `elidex-style` computed-style / pseudo-element writes),
/// so the stamp write bumps NO version counter — the re-collection cannot
/// self-trigger (E11 false-positive direction). The component is
/// reclaimed at document teardown (`despawn_subtree`); a mid-life removal
/// is a detach, so a script-removed owner keeps its stamp but drops out
/// of the collection via the connectedness (tree-walk) filter.
pub struct CollectedStylesheet {
    /// The parsed stylesheet as of `version`, shared (`Arc`) with the
    /// cascade-input `Vec` that `collect_document_stylesheets` returns —
    /// a cache hit is a pointer bump, never a deep `Stylesheet` clone.
    pub parsed: Arc<Stylesheet>,
    /// The owner's `sheet_version` at parse time.
    pub version: u64,
    source: Option<Arc<str>>,
    bytes: usize,
    scope: Scope,
    href: Option<String>,
    registry: Option<Arc<elidex_plugin::CssPropertyRegistry>>,
}

fn collect_owner(
    owner: Entity,
    dom: &mut EcsDom,
    scope: Scope,
    registry: Option<&Arc<elidex_plugin::CssPropertyRegistry>>,
    parse_fn: &impl Fn(&str) -> Arc<Stylesheet>,
) -> (Arc<Stylesheet>, usize) {
    let version = sheet_version(owner, dom);
    let link = dom.world().get::<&LinkStylesheet>(owner).ok();
    let source = link.as_ref().map(|l| &l.source);
    let href = link.as_ref().map(|l| l.href.as_str());
    let cached = dom
        .world()
        .get::<&CollectedStylesheet>(owner)
        .ok()
        .filter(|c| {
            c.scope == scope
                && same_source(c.version, c.source.as_ref(), version, source)
                && c.href.as_deref() == href
                && c.registry.as_ref().map(Arc::as_ptr) == registry.map(Arc::as_ptr)
        })
        .map(|c| (Arc::clone(&c.parsed), c.bytes));
    if let Some(parsed) = cached {
        return parsed;
    }
    // Miss: one injected parse over the shared owner-source branch
    // (`parse_fn` already yields an `Arc`), then one `Arc` bump — one
    // reference for the cascade input, one for the stamp.
    let source = source.cloned();
    let href = href.map(str::to_owned);
    drop(link);
    let (mut parsed, bytes) = with_owner_source(owner, dom, |css| (parse_fn(css), css.len()));
    // The injected parser may share one parse between unrelated owners.
    let location = href.as_deref().and_then(|s| url::Url::parse(s).ok());
    if parsed.location() != location.as_ref() {
        Arc::make_mut(&mut parsed).bind_location(location);
    }

    // Raw non-instrumented stamp write (see [`CollectedStylesheet`]):
    // routing this through an instrumented mutation path would bump the
    // very versions the collect compares (and the document-root change
    // signal) on every re-parse — self-triggering re-parse + spurious
    // renders (E11 false-positive direction).
    let _ = dom.world_mut().insert_one(
        owner,
        CollectedStylesheet {
            parsed: Arc::clone(&parsed),
            scope,
            bytes,
            version,
            source,
            href,
            registry: registry.cloned(),
        },
    );
    (parsed, bytes)
}

// Count the scalar UTF-8 input across the entire walk. As before, admit
// the last complete owner even if it takes the walk over the threshold.
pub(crate) const MAX_SHADOW_CSS_SIZE: usize = 1_000_000;

pub(crate) fn collect_shadow_styles(
    dom: &mut EcsDom,
    root: Entity,
    total: &mut usize,
) -> Vec<Arc<Stylesheet>> {
    let mut sheets = Vec::new();
    let mut remaining = dom.world().len();
    let mut stack = vec![dom.checked_physical_children(root).0.into_iter()];
    while *total < MAX_SHADOW_CSS_SIZE && remaining > 0 {
        let Some(children) = stack.last_mut() else {
            break;
        };
        let Some(owner) = children.next() else {
            stack.pop();
            continue;
        };
        remaining -= 1;
        if !dom.matches_element_name(owner, elidex_ecs::ElementNameQuery::Html("style"))
            && !dom.matches_element_name(owner, elidex_ecs::ElementNameQuery::Svg("style"))
        {
            stack.push(dom.checked_physical_children(owner).0.into_iter());
            continue;
        }
        let (sheet, bytes) = collect_owner(owner, dom, Scope::Shadow, None, &parse_shadow);
        *total = total.saturating_add(bytes);
        sheets.push(sheet);
    }
    sheets
}

fn parse_shadow(css: &str) -> Arc<Stylesheet> {
    if css.trim_matches([' ', '\t', '\r', '\n', '\x0c']).is_empty() {
        return Arc::new(Stylesheet::empty(Origin::Author));
    }
    Arc::new(Stylesheet::parse_with_shared_registry(
        css,
        Origin::Author,
        crate::shared_default_registry(),
    ))
}
