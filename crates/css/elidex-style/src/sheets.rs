//! CSSOM §6.2. Collect sheets in physical tree order and parse each owner
//! independently. A style element can move between document and shadow
//! scopes, which use different parsers even without a custom registry.
use elidex_css::media::{evaluate, parse_media_query_list, MediaEnvironment, MediaQueryList};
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

/// CSSOM §6.1: the media attribute belongs to the owner, even when
/// several owners share the same parsed rules.
#[derive(Clone, Debug)]
pub struct OwnerSheet {
    pub parsed: Arc<Stylesheet>,
    media: Option<Arc<OwnerMedia>>,
}

#[derive(Debug)]
struct OwnerMedia {
    text: elidex_plugin::DomString,
    queries: MediaQueryList,
}

impl From<Stylesheet> for OwnerSheet {
    fn from(parsed: Stylesheet) -> Self {
        Self {
            parsed: Arc::new(parsed),
            media: None,
        }
    }
}

impl OwnerSheet {
    pub(crate) fn depends_on_paper_size(&self) -> bool {
        self.media
            .as_ref()
            .is_some_and(|m| m.queries.depends_on_paper_size())
    }

    /// HTML §§4.2.4.1 and 4.2.6. Evaluate at use time, never at fetch time.
    #[must_use]
    pub fn applies(&self, env: &MediaEnvironment) -> bool {
        self.media
            .as_ref()
            .is_none_or(|m| evaluate(&m.queries, env))
    }
}

/// Select once per pass in tree order, using the same environment as inner @media.
#[must_use]
pub fn applicable<'a>(sheets: &'a [OwnerSheet], env: &MediaEnvironment) -> Vec<&'a Stylesheet> {
    sheets
        .iter()
        .filter(|s| s.applies(env))
        .map(|s| s.parsed.as_ref())
        .collect()
}

/// Collect one document owner selected by the caller's tree-version cache.
/// The supplied parser may be shared across owners.
pub fn collect_document_owner(
    owner: Entity,
    dom: &mut EcsDom,
    registry: Option<&Arc<elidex_plugin::CssPropertyRegistry>>,
    parse_fn: &impl Fn(&str) -> Arc<Stylesheet>,
) -> OwnerSheet {
    collect_owner(owner, dom, Scope::Document, registry, parse_fn).0
}

/// Per-owner parsed-stylesheet cache backing
/// `collect_document_stylesheets` — derived data stamped on the owner
/// entity as an ECS component (CLAUDE.md side-store rule: per-entity,
/// `Send + Sync`, not a per-VM identity handle ⇒ component, not a
/// side map).
///
/// An unchanged version lets us skip reading inline text. A changed one
/// requires a comparison because an attribute edit can leave the CSS intact.
/// The component is written through the raw,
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
    /// The owner's `sheet_version` at last collection.
    pub version: u64,
    source: Option<Arc<str>>,
    // Attribute edits advance the subtree version too. Keep the original
    // inline text to distinguish them from CSSOM write-back.
    inline_text: Option<Box<str>>,
    media: Option<Arc<OwnerMedia>>,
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
) -> (OwnerSheet, usize) {
    let version = sheet_version(owner, dom);
    let link = dom.world().get::<&LinkStylesheet>(owner).ok();
    let source = link.as_ref().map(|l| &l.source);
    let href = link.as_ref().map(|l| l.href.as_str());
    let mut cached = dom.world().get::<&mut CollectedStylesheet>(owner).ok();
    let media = dom.with_attribute(owner, "media", |text| {
        let text = text?;
        if let Some(old) = cached
            .as_ref()
            .and_then(|c| c.media.as_ref())
            .filter(|m| &m.text == text)
        {
            return Some(Arc::clone(old));
        }
        Some(Arc::new(OwnerMedia {
            text: text.clone(),
            queries: parse_media_query_list(&text.to_scalar()),
        }))
    });
    let mut inline_text = None;
    if let Some(c) = cached.as_mut().filter(|c| {
        c.scope == scope
            && c.href.as_deref() == href
            && c.registry.as_ref().map(Arc::as_ptr) == registry.map(Arc::as_ptr)
    }) {
        let mut reusable = same_source(c.version, c.source.as_ref(), version, source);
        if !reusable && link.is_none() {
            let text = with_owner_source(owner, dom, |css| Box::<str>::from(css));
            reusable = c.inline_text.as_ref() == Some(&text);
            inline_text = Some(text);
        }
        if reusable {
            c.version = version;
            c.media.clone_from(&media);
            return (
                OwnerSheet {
                    parsed: Arc::clone(&c.parsed),
                    media,
                },
                c.bytes,
            );
        }
    }
    drop(cached);
    let source = source.cloned();
    let href = href.map(str::to_owned);
    drop(link);
    let (mut parsed, bytes) = if let Some(text) = &inline_text {
        (parse_fn(text), text.len())
    } else {
        with_owner_source(owner, dom, |css| {
            if source.is_none() {
                inline_text = Some(css.into());
            }
            (parse_fn(css), css.len())
        })
    };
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
            inline_text,
            media: media.clone(),
            href,
            registry: registry.cloned(),
        },
    );
    (OwnerSheet { parsed, media }, bytes)
}

// Count the scalar UTF-8 input across the entire walk. As before, admit
// the last complete owner even if it takes the walk over the threshold.
pub(crate) const MAX_SHADOW_CSS_SIZE: usize = 1_000_000;

pub(crate) fn collect_shadow_styles(
    dom: &mut EcsDom,
    root: Entity,
    total: &mut usize,
    media: &MediaEnvironment,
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
        if sheet.applies(media) {
            sheets.push(sheet.parsed);
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_css::media::ColorScheme;
    use elidex_ecs::Attributes;
    use std::cell::Cell;

    #[test]
    fn owner_cache_separates_text_queries_and_environment() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let css = "p { color: red }";
        let owners: Vec<_> = (0..128)
            .map(|_| {
                let owner = dom.create_element_ownerless_fixture("style", Attributes::default());
                let text = dom.create_text_ownerless_fixture(css);
                assert!(dom.append_child(owner, text));
                assert!(dom.append_child(root, owner));
                dom.set_attribute(owner, "media", "(prefers-color-scheme: dark)");
                owner
            })
            .collect();
        let parses = Cell::new(0);
        let collect = |dom: &mut EcsDom| {
            owners
                .iter()
                .map(|&owner| {
                    collect_document_owner(owner, dom, None, &|text| {
                        parses.set(parses.get() + 1);
                        Arc::new(elidex_css::parse_stylesheet(text, Origin::Author))
                    })
                })
                .collect::<Vec<_>>()
        };
        let first = collect(&mut dom);
        assert_eq!(parses.get(), owners.len());
        let retained: usize = owners
            .iter()
            .map(|&owner| {
                let c = dom.world().get::<&CollectedStylesheet>(owner).unwrap();
                c.inline_text.as_ref().unwrap().len()
            })
            .sum();
        assert_eq!(retained, owners.len() * css.len());
        let light = MediaEnvironment::default();
        let dark = MediaEnvironment {
            color_scheme: ColorScheme::Dark,
            ..light
        };
        assert!(applicable(&first, &light).is_empty());
        dom.set_attribute(owners[0], "media", "all");
        let changed = collect(&mut dom);
        assert_eq!(applicable(&changed, &light).len(), 1);
        assert_eq!(applicable(&changed, &dark).len(), owners.len());
        let again = collect(&mut dom);
        assert_eq!(applicable(&again, &light).len(), 1);
        assert_eq!(parses.get(), owners.len());
        let new_queries = |a: &[OwnerSheet], b: &[OwnerSheet]| {
            a.iter()
                .zip(b)
                .filter(|(a, b)| !Arc::ptr_eq(a.media.as_ref().unwrap(), b.media.as_ref().unwrap()))
                .count()
        };
        assert_eq!(new_queries(&first, &changed), 1);
        assert_eq!(new_queries(&changed, &again), 0);
    }
}
